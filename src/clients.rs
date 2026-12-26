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
//! [`Clients`] knows who is connected: the host, whose input and size count, and the guests
//! who watch (WMSHARE-001).
//!
//! No session state here, so all of it is tested without a terminal or an app server.

use crate::buffer::CellBuffer;
use crate::compositor::{CellChange, Compositor};
use crate::display::{ClientCaps, ColorDepth};
use crate::protocol::{ClientRole, ViewAs};
use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Write;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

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
        drop(s);
        self.wait_closed(limit);
    }

    /// Wait, at most `limit`, until the last message is out. Before this process exits.
    pub fn wait_closed(&self, limit: Duration) {
        let s = lock(&self.shared.0);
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
    /// Who this is. `None` for a client in control that has not said so, which is an older
    /// one: it can not watch.
    pub who: Option<Guest>,
    /// It attached normally or with `attach -d` or `-c`, so it may have control. Never true for a
    /// guest (`attach -r`).
    pub may_control: bool,
    /// The size of its terminal.
    pub size: (i32, i32),
    /// What its terminal can show, once it said so.
    pub caps: Option<ClientCaps>,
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
        Client { id, slot, who: None, may_control: false, size: (80, 24), caps: None, packed: false, clear: true, shown: None, sent_images: HashSet::new(), last_idle: None }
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

    /// Whether the difference of one frame is all this client needs.
    pub fn in_step(&self) -> bool {
        !self.clear && self.shown.is_none()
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

/// Somebody who watches, as the host sees them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guest {
    pub id: u32,
    pub name: String,
    /// The address of its ssh connection, or empty.
    pub from: String,
}

/// Most guests at a time, and most clients that had control before. Each one costs a thread, a copy of the screen when it is slow, and
/// its frames; the limit keeps a mistake (a loop that attaches) from growing without end.
pub const MAX_GUESTS: usize = 8;
/// How long guests keep the desktop after the connection of the host is gone (WMSHARE-006).
pub const HOST_GRACE: Duration = Duration::from_secs(60);
/// Longest guest name, so that the marker and the menu stay small.
const NAME_LEN: usize = 24;

/// Everyone connected to the session.
#[derive(Default)]
pub struct Clients {
    pub list: Vec<Client>,
    last_id: u32,
    /// The client whose input and size count. `None` while its connection is gone.
    pub host: Option<u32>,
    /// Since when the host is gone.
    pub host_gone: Option<Instant>,
    /// Clients that had control and watch now, the last one at the end.
    former: Vec<u32>,
    /// What the host's terminal can show. Kept while it is gone, so that the look of the
    /// desktop does not change for that time.
    host_caps: ClientCaps,
}

impl Clients {
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Client> {
        self.list.iter_mut().find(|c| c.id == id)
    }

    /// Everyone who watches: guests, and clients that had control before.
    pub fn viewers(&self) -> impl Iterator<Item = &Guest> {
        self.list.iter().filter(|c| Some(c.id) != self.host).filter_map(|c| c.who.as_ref())
    }

    /// What this client may do now.
    pub fn role(&self, c: &Client) -> ClientRole {
        match (Some(c.id) == self.host, c.may_control) {
            (true, _) => ClientRole::Controller,
            (_, true) => ClientRole::HostViewing,
            _ => ClientRole::GuestViewing,
        }
    }

    /// Who has control, for those who had it before.
    pub fn controller(&self) -> Option<String> {
        let host = self.list.iter().find(|c| Some(c.id) == self.host)?;
        Some(match &host.who {
            Some(w) if w.from.is_empty() => w.name.clone(),
            Some(w) => format!("{} ({})", w.name, w.from),
            None => "another terminal".into(),
        })
    }

    /// The client that gets control when the host leaves: the last one that had it.
    pub fn next_host(&self) -> Option<u32> {
        self.former.last().copied()
    }

    /// The client that had control the longest time ago, when there are too many of them.
    pub fn too_many(&self) -> Option<u32> {
        (self.former.len() > MAX_GUESTS).then(|| self.former[0])
    }

    /// The only place where control moves. The old host, if it is still here, watches from
    /// now on. False when this client may not have control.
    pub fn give_control(&mut self, id: u32) -> bool {
        let Some(c) = self.list.iter().find(|c| c.id == id && c.may_control) else { return false };
        // An older client that does not report its display gets the full colour default,
        // not what the client before it had.
        self.host_caps = c.caps.unwrap_or_default();
        if let Some(old) = self.host.filter(|old| *old != id) {
            self.former.push(old);
        }
        self.former.retain(|f| *f != id);
        self.host = Some(id);
        self.host_gone = None;
        true
    }

    fn add(&mut self, slot: Slot) -> &mut Client {
        self.last_id += 1;
        self.list.push(Client::new(self.last_id, slot));
        self.list.last_mut().expect("just added")
    }

    /// Add a new client and give it control.
    pub fn add_host(&mut self, slot: Slot) -> u32 {
        let client = self.add(slot);
        client.may_control = true;
        let id = client.id;
        self.give_control(id);
        id
    }

    /// Whether another guest may join; if not, what to tell it.
    pub fn may_join(&self) -> Result<(), &'static str> {
        if self.host.is_none() {
            return Err("the host of this session is away; try again later");
        }
        if self.list.iter().filter(|c| !c.may_control).count() >= MAX_GUESTS {
            return Err("this session has as many guests as it can take");
        }
        Ok(())
    }

    /// Add a client that watches: a guest, or one that had control and comes back.
    pub fn add_viewer(&mut self, slot: Slot, view: &ViewAs) -> Guest {
        let client = self.add(slot);
        client.may_control = view.had_control;
        let id = client.id;
        if view.had_control {
            self.former.push(id);
        }
        self.introduce(id, &view.name, &view.from).expect("just added")
    }

    /// Note who a client is. Its name and address come from outside: they are made safe and
    /// short, and a name that is taken gets a number.
    pub fn introduce(&mut self, id: u32, name: &str, from: &str) -> Option<Guest> {
        let clean = |s: &str| crate::notify::clean(s, NAME_LEN, false);
        let default = if self.get_mut(id)?.may_control { "terminal" } else { "guest" };
        let wanted = Some(clean(name)).filter(|n| !n.is_empty()).unwrap_or_else(|| default.into());
        let taken = |n: &str| self.list.iter().any(|c| c.id != id && c.who.as_ref().is_some_and(|w| w.name == n));
        let name = std::iter::once(wanted.clone())
            .chain((2..).map(|i| format!("{wanted} {i}")))
            .find(|n| !taken(n))
            .expect("one of endless names is free");
        let guest = Guest { id, name, from: clean(from) };
        self.get_mut(id)?.who = Some(guest.clone());
        Some(guest)
    }

    /// Take a client out of the list. A host that goes this way starts the grace time.
    pub fn remove(&mut self, id: u32, now: Instant) -> Option<Client> {
        let i = self.list.iter().position(|c| c.id == id)?;
        if self.host == Some(id) {
            self.host = None;
            self.host_gone = Some(now);
        }
        self.former.retain(|f| *f != id);
        Some(self.list.remove(i))
    }

    /// The part of the grace time that is left; `None` with a host.
    pub fn grace_left(&self, now: Instant) -> Option<Duration> {
        self.host_gone.map(|t| HOST_GRACE.saturating_sub(now.duration_since(t)))
    }

    /// Note what a client's terminal can show.
    pub fn set_caps(&mut self, id: u32, caps: ClientCaps) {
        if self.host == Some(id) {
            self.host_caps = caps;
        }
        if let Some(c) = self.get_mut(id) {
            c.caps = Some(caps);
        }
    }

    /// What the session draws for: pictures as soon as one terminal can show them, since the
    /// others turn them into blocks (WMSHARE-003). Everything about the console and full
    /// screen programs is the host's, because those run in its terminal.
    pub fn caps(&self) -> ClientCaps {
        let mut all = self.host_caps;
        for c in self.list.iter().filter(|c| Some(c.id) != self.host).filter_map(|c| c.caps) {
            // The theme is adapted to a terminal with few colours, and the host has to be
            // able to read it. Between the rich depths the better one wins: a terminal
            // reduces those without a loss that matters.
            if all.colors >= ColorDepth::Ansi256 {
                all.colors = all.colors.max(c.colors);
            }
            // Pictures are sized in pixels: take the cell of a terminal that shows them.
            if c.kitty_graphics && (!all.kitty_graphics || all.cell_px == (0, 0)) && c.cell_px != (0, 0) {
                all.cell_px = c.cell_px;
            }
            all.kitty_graphics |= c.kitty_graphics;
            all.image_layers |= c.image_layers;
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor::Layer;
    use crate::geometry::Point;
    use std::io::Read;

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

    fn joined(clients: &mut Clients, name: &str) -> Guest {
        let (slot, _) = pair();
        clients.add_viewer(slot, &ViewAs { name: name.into(), ..Default::default() })
    }

    /// WMSHARE-004: control goes to clients that had it, never to a guest.
    #[test]
    fn control_moves_between_clients_that_had_it() {
        let mut c = Clients::default();
        let now = Instant::now();
        let a = c.add_host(pair().0);
        c.introduce(a, "Anna", "192.0.2.7");
        let guest = joined(&mut c, "Gus").id;
        assert!(!c.give_control(guest) && c.host == Some(a), "a guest never gets it");
        assert_eq!(c.next_host(), None);
        let b = c.add_host(pair().0);
        assert_eq!((c.host, c.next_host()), (Some(b), Some(a)));
        c.introduce(b, "", "");
        assert_eq!(c.controller().as_deref(), Some("terminal"));
        assert_eq!(c.viewers().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["Anna", "Gus"]);
        let role = |c: &Clients, id| c.role(c.list.iter().find(|x| x.id == id).unwrap());
        assert_eq!([a, b, guest].map(|id| role(&c, id)), [ClientRole::HostViewing, ClientRole::Controller, ClientRole::GuestViewing]);
        // Back to Anna, and the other one is next now.
        assert!(c.give_control(a));
        assert_eq!((c.host, c.next_host(), c.controller().as_deref()), (Some(a), Some(b), Some("Anna (192.0.2.7)")));
        // A connection that drops starts the grace time, which ends when somebody takes over.
        c.remove(a, now);
        assert_eq!((c.host, c.next_host()), (None, Some(b)));
        assert!(c.grace_left(now).is_some());
        assert!(c.give_control(b) && c.grace_left(now).is_none());
        assert_eq!(c.next_host(), None, "a client that left is forgotten");
        // One that had control and comes back does not count for the limit of guests.
        c.add_viewer(pair().0, &ViewAs { had_control: true, ..Default::default() });
        for _ in 1..MAX_GUESTS {
            c.may_join().unwrap();
            joined(&mut c, "x");
        }
        assert!(c.may_join().is_err());
    }

    #[test]
    fn guests_need_a_host_and_are_limited() {
        let mut c = Clients::default();
        assert!(c.may_join().is_err(), "nobody is there");
        let host = c.add_host(pair().0);
        for _ in 0..MAX_GUESTS {
            c.may_join().unwrap();
            joined(&mut c, "x");
        }
        assert!(c.may_join().unwrap_err().contains("guests"));
        let now = Instant::now();
        let first = c.viewers().next().unwrap().id;
        c.remove(first, now);
        assert!(c.may_join().is_ok() && c.host_gone.is_none(), "a guest that leaves starts nothing");
        // The host's connection drops: 60 seconds, and nobody joins meanwhile.
        c.remove(host, now);
        assert!(c.may_join().unwrap_err().contains("away"));
        assert_eq!(c.grace_left(now), Some(HOST_GRACE));
        assert_eq!(c.grace_left(now + Duration::from_secs(50)), Some(Duration::from_secs(10)));
        assert_eq!(c.grace_left(now + Duration::from_secs(90)), Some(Duration::ZERO));
        c.add_host(pair().0);
        assert_eq!(c.grace_left(now), None);
    }

    #[test]
    fn guest_names_are_safe_short_and_different() {
        let mut c = Clients::default();
        assert_eq!(joined(&mut c, " Anna\x1b[2J ").name, "Anna [2J");
        assert_eq!(joined(&mut c, "").name, "guest");
        assert_eq!(joined(&mut c, "\u{202e}").name, "guest 2");
        assert_eq!(joined(&mut c, "guest").name, "guest 3");
        assert_eq!(joined(&mut c, &"n".repeat(500)).name.len(), NAME_LEN);
    }

    #[test]
    fn pictures_come_with_the_first_terminal_that_shows_them() {
        let mut c = Clients::default();
        let host = c.add_host(pair().0);
        let text = ClientCaps { colors: ColorDepth::Ansi256, vt_console: true, cell_px: (7, 14), ..Default::default() };
        c.set_caps(host, text);
        assert_eq!(c.caps(), text, "one client: as it says");
        let kitty = ClientCaps { colors: ColorDepth::TrueColor, kitty_graphics: true, image_layers: true, cell_px: (10, 20), fb_device: true, ..Default::default() };
        let guest = joined(&mut c, "a").id;
        c.set_caps(guest, kitty);
        let all = c.caps();
        assert!(all.kitty_graphics && all.image_layers && all.colors == ColorDepth::TrueColor && all.cell_px == (10, 20));
        assert!(all.vt_console && !all.fb_device, "the console is the host's");
        // A host with few colours keeps a theme it can read.
        c.set_caps(host, ClientCaps { colors: ColorDepth::Ansi16, ..text });
        assert_eq!(c.caps().colors, ColorDepth::Ansi16);
        // A host with graphics keeps its own cell size, and its caps while it is gone.
        c.set_caps(host, ClientCaps { cell_px: (8, 16), ..kitty });
        c.remove(guest, Instant::now());
        let before = c.caps();
        c.remove(host, Instant::now());
        assert_eq!((c.caps(), c.caps().cell_px), (before, (8, 16)));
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
