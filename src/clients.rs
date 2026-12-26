//! The terminals connected to the daemon, and how each one gets its frames (WMSHARE-005).
//!
//! The render loop draws the desktop once per tick and must never wait for a client: one
//! slow ssh connection would stop the apps and everybody else. So every client has a
//! [`Slot`] with a thread of its own that does the blocking write, and the loop only hands
//! a message over when the previous one is out.
//!
//! A client that is not ready misses frames. Nothing is queued for it, because old frames
//! are worthless once a newer one exists. Instead [`Client`] remembers which screen the
//! client has, and [`Client::cells_to_send`] gives the difference to the newest screen
//! when the client is ready again. Memory stays bounded: one message and one screen.
//!
//! No session state here, so all of it is tested without a terminal or an app server.

use crate::buffer::CellBuffer;
use crate::compositor::{CellChange, Compositor};
use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Write;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// A serialized message. Shared and not copied: the writer thread and
/// [`Client::last_idle`] hold the same bytes.
pub type Bytes = Arc<Vec<u8>>;

/// What the render loop and the writer thread of one client tell each other.
#[derive(Default)]
struct SlotState {
    /// Handed over, not yet picked up by the writer.
    next: Option<Bytes>,
    /// The last message. Goes out after `next`, then the connection closes.
    last: Option<Bytes>,
    /// The writer is inside a blocking write.
    writing: bool,
    /// The render loop asked while the slot was taken: wake it when the slot is free, or
    /// an idle desktop would show the newest screen only at the next idle tick.
    wanted: bool,
    /// [`Slot::finish`] was called; the writer closes the connection when it is done.
    finishing: bool,
    /// Nothing more can be sent: the client is gone, or everything is out.
    closed: bool,
}

/// The writing side of one client: at most one message under way.
pub struct Slot {
    shared: Arc<(Mutex<SlotState>, Condvar)>,
    stream: UnixStream,
}

/// A panic in one thread must not take the others down with a poisoned lock.
fn lock(m: &Mutex<SlotState>) -> MutexGuard<'_, SlotState> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Slot {
    /// Start the writer thread for `stream`. `wake` cuts the render loop's idle wait short.
    pub fn new(stream: UnixStream, wake: fn()) -> std::io::Result<Slot> {
        let shared = Arc::new((Mutex::new(SlotState::default()), Condvar::new()));
        let theirs = Arc::clone(&shared);
        let out = stream.try_clone()?;
        std::thread::Builder::new().name("client-writer".into()).spawn(move || write_loop(&theirs, out, wake))?;
        Ok(Slot { shared, stream })
    }

    /// Whether a message can be handed over now. If not, the render loop is woken as soon
    /// as it can.
    pub fn free(&self) -> bool {
        let mut s = lock(&self.shared.0);
        let taken = s.writing || s.next.is_some();
        s.wanted = taken;
        !taken
    }

    /// Hand over one message. Only after [`free`](Self::free) said yes: a message that is
    /// still waiting would be replaced, and the client would miss its changes.
    pub fn send(&self, bytes: Bytes) {
        let mut s = lock(&self.shared.0);
        debug_assert!(s.next.is_none(), "a waiting message would be lost");
        s.next = Some(bytes);
        self.shared.1.notify_all();
    }

    /// Send a last message, also when another one is under way, then close the connection.
    /// Waits at most `limit` for it. The writer goes on after that, so a limit of zero is
    /// right unless this process is about to exit.
    pub fn finish(&self, bytes: Bytes, limit: Duration) {
        let mut s = lock(&self.shared.0);
        s.last = Some(bytes);
        s.finishing = true;
        self.shared.1.notify_all();
        let _ = self.shared.1.wait_timeout_while(s, limit, |s| !s.closed);
    }

    /// Whether the client is gone.
    pub fn closed(&self) -> bool {
        lock(&self.shared.0).closed
    }
}

impl Drop for Slot {
    /// Ends the writer thread. After [`finish`](Self::finish) it ends by itself, and
    /// closing here would cut the last message off.
    fn drop(&mut self) {
        let mut s = lock(&self.shared.0);
        if s.finishing {
            return;
        }
        s.closed = true;
        self.shared.1.notify_all();
        // Also ends a write that is blocked because the client does not read.
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

/// The writer thread: wait for a message, write it with the lock released, repeat.
fn write_loop(shared: &(Mutex<SlotState>, Condvar), mut out: UnixStream, wake: fn()) {
    let (state, changed) = shared;
    loop {
        let bytes = {
            let mut s = lock(state);
            loop {
                if s.closed {
                    return;
                }
                if let Some(b) = s.next.take().or_else(|| s.last.take()) {
                    s.writing = true;
                    break b;
                }
                // Everything is out, the last message included.
                if s.finishing {
                    s.closed = true;
                    changed.notify_all();
                    let _ = out.shutdown(Shutdown::Both);
                    return;
                }
                s = changed.wait(s).unwrap_or_else(|e| e.into_inner());
            }
        };
        let ok = out.write_all(&bytes).is_ok();
        // Free the message before saying so, not when the next one comes.
        drop(bytes);
        let mut s = lock(state);
        s.writing = false;
        s.closed |= !ok;
        let wanted = std::mem::take(&mut s.wanted);
        changed.notify_all();
        drop(s);
        // A client that is gone also has to be noticed at once.
        if wanted || !ok {
            wake();
        }
    }
}

/// One connected terminal: what it can read and what it already has.
pub struct Client {
    pub id: u32,
    pub slot: Slot,
    /// It reads packed `spans` (it said so in its `Caps`).
    pub packed: bool,
    /// Ask it to wipe the terminal (cells and images) before the next frame. Set on attach
    /// and on every resize: the emulator may have reflowed cells and kept images that the
    /// stream of differences does not know about, so only a full start is right.
    pub clear: bool,
    /// The screen it has, when that is not the committed one: it missed a frame.
    shown: Option<CellBuffer>,
    /// Images it has the bytes of.
    pub sent_images: HashSet<u64>,
    /// The last message, when that carried only state, so an identical one is not sent again.
    pub last_idle: Option<Bytes>,
}

impl Client {
    /// A client that has just connected: it has nothing yet, so its first frame is a full one.
    pub fn new(id: u32, slot: Slot) -> Client {
        Client { id, slot, packed: false, clear: true, shown: None, sent_images: HashSet::new(), last_idle: None }
    }

    /// Start over with a full frame. The wipe also frees the client's image data.
    pub fn restart(&mut self) {
        self.clear = true;
        self.shown = None;
        self.sent_images.clear();
    }

    /// The client misses the frame that is about to be committed. Call before
    /// [`Compositor::commit`]: `front` is then the screen the client has, if this is the
    /// first frame it misses. A client that starts over gets everything anyway.
    pub fn miss(&mut self, front: &CellBuffer) {
        if !self.clear && self.shown.is_none() {
            self.shown = Some(front.clone());
        }
    }

    /// The cells that bring this client to the committed screen, after which it is in step.
    /// `changes` are those of the frame just committed, which is all that a client in step
    /// needs. Clears `clear`: the caller passes it on in the same message.
    pub fn cells_to_send<'a>(&mut self, comp: &Compositor, changes: &'a [CellChange]) -> Cow<'a, [CellChange]> {
        let shown = self.shown.take();
        if std::mem::take(&mut self.clear) {
            return Cow::Owned(comp.diff_from(&CellBuffer::new(comp.width(), comp.height())));
        }
        match shown {
            Some(old) => Cow::Owned(comp.diff_from(&old)),
            None => Cow::Borrowed(changes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor::Layer;
    use crate::geometry::Point;
    use std::io::Read;
    use std::time::Instant;

    fn no_wake() {}

    fn pair() -> (Slot, UnixStream) {
        let (a, b) = UnixStream::pair().unwrap();
        (Slot::new(a, no_wake).unwrap(), b)
    }

    /// Bigger than any socket buffer, so writing it blocks until the other side reads.
    fn big(byte: u8) -> Bytes {
        Arc::new(vec![byte; 8 << 20])
    }

    fn until(what: &str, f: impl Fn() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_client_that_does_not_read_blocks_nobody() {
        let (slot, mut client) = pair();
        assert!(slot.free());
        let t = Instant::now();
        slot.send(big(1));
        assert!(!slot.free(), "one message under way");
        assert!(t.elapsed() < Duration::from_secs(1), "handing over does not wait");
        // It reads after all: the whole message arrives and the slot is free again.
        let mut buf = vec![0; 8 << 20];
        client.read_exact(&mut buf).unwrap();
        assert!(buf.iter().all(|&b| b == 1));
        until("slot never free", || slot.free());
    }

    #[test]
    fn the_loop_is_woken_when_a_slot_it_asked_for_is_free() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static WOKEN: AtomicUsize = AtomicUsize::new(0);
        fn count() {
            WOKEN.fetch_add(1, Ordering::SeqCst);
        }
        let (a, mut client) = UnixStream::pair().unwrap();
        let slot = Slot::new(a, count).unwrap();
        // Nobody asked: no wake, or an idle desktop would never rest.
        slot.send(Arc::new(vec![7; 10]));
        client.read_exact(&mut [0; 10]).unwrap();
        until("not written", || !lock(&slot.shared.0).writing && lock(&slot.shared.0).next.is_none());
        assert_eq!(WOKEN.load(Ordering::SeqCst), 0);
        slot.send(big(2));
        assert!(!slot.free());
        client.read_exact(&mut vec![0; 8 << 20]).unwrap();
        until("never woken", || WOKEN.load(Ordering::SeqCst) == 1);
    }

    #[test]
    fn the_last_message_follows_the_one_under_way_and_closes() {
        let (slot, mut client) = pair();
        slot.send(big(1));
        let t = Instant::now();
        // Nobody reads: gives up after the limit, and dropping the slot cuts nothing off.
        slot.finish(Arc::new(b"bye".to_vec()), Duration::from_millis(50));
        assert!(t.elapsed() < Duration::from_secs(5));
        drop(slot);
        let mut buf = Vec::new();
        client.read_to_end(&mut buf).unwrap();
        assert_eq!(buf.len(), (8 << 20) + 3);
        assert!(buf.ends_with(b"bye"));
    }

    #[test]
    fn finish_returns_when_the_message_is_out() {
        let (slot, mut client) = pair();
        let t = Instant::now();
        slot.finish(Arc::new(b"bye".to_vec()), Duration::from_secs(30));
        assert!(t.elapsed() < Duration::from_secs(10));
        assert!(slot.closed());
        let mut buf = Vec::new();
        client.read_to_end(&mut buf).unwrap();
        assert_eq!(buf, b"bye");
    }

    #[test]
    fn a_client_that_is_gone_is_noticed() {
        let (slot, client) = pair();
        drop(client);
        slot.send(Arc::new(vec![1; 10]));
        until("never closed", || slot.closed());
    }

    #[test]
    fn dropping_the_slot_ends_a_blocked_write() {
        let (slot, client) = pair();
        slot.send(big(1));
        assert!(!slot.free());
        let shared = Arc::downgrade(&slot.shared);
        drop(slot);
        until("writer thread still there", || shared.strong_count() == 0);
        drop(client);
    }

    /// The point of it all: whatever frames a client misses, it ends with the right screen.
    #[test]
    fn a_client_that_misses_frames_ends_with_the_newest_screen() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let (slot, _client) = pair();
        let mut c = Client::new(1, slot);
        let (mut w, mut h) = (12, 5);
        let mut comp = Compositor::new(w, h);
        let mut screen = CellBuffer::new(w, h);
        for _ in 0..2000 {
            match rnd(50) {
                // The terminal changes size: everything starts over.
                0 => {
                    (w, h) = (8 + rnd(8) as i32, 3 + rnd(4) as i32);
                    comp.resize(w, h);
                    c.restart();
                }
                // Only the client starts over (another color depth).
                1 => c.restart(),
                _ => {}
            }
            let mut buf = CellBuffer::new(w, h);
            for _ in 0..rnd(4) {
                let mut cell = *buf.get(0, 0).unwrap();
                cell.ch = (b'a' + rnd(26) as u8) as char;
                buf.set(rnd(w as u64) as i32, rnd(h as u64) as i32, cell);
            }
            comp.composite(&[Layer { z: 0, origin: Point::new(0, 0), buf, opacity: 1.0, scissor: None }], None);
            let changes = comp.diff();
            let ready = rnd(3) == 0;
            if !ready {
                c.miss(comp.front());
            }
            comp.commit();
            if ready {
                if c.clear {
                    screen = CellBuffer::new(w, h);
                }
                for ch in c.cells_to_send(&comp, &changes).iter() {
                    screen.set(ch.x, ch.y, ch.cell);
                }
                assert_eq!(&screen, comp.front());
            }
        }
    }
}
