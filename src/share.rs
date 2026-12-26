//! Sharing the desktop with a program on this computer: `tetron-wm share` prints
//! it as JSON lines, cells and pictures, until it ends. tetron-ladybird shows
//! it to a page that asks for the screen ("Present now" in Google Meet).
//!
//! Independent of the Chromecast cast ([`crate::cast`]): both can run at once,
//! and this needs neither casttui nor the network, only the control socket,
//! which is the user's own.
//!
//! Events: those of the cast protocol (`hello`, `full`, `diff`, `cursor`,
//! `status`), and for the pictures `image` (`id`, `png` in base64), each once
//! before it is first placed, and `place` (`list` of
//! `[id, x, y, w, h, [sx, sy, sw, sh] or null, z]` in cells): all pictures there
//! are from now on, lowest first. A picture in no list any more can be
//! forgotten. With z below 0 it lies under the cells and shows where a cell's
//! background is [`crate::cell::Rgba::TERM_BG`], else over them. `alive` is
//! sent when nothing happens, so that an end is noticed.

use crate::buffer::CellBuffer;
use crate::cast::{events_for, Snapshot};
use crate::protocol::ImagePlacement;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// At most this often the screen goes out: a video in a window makes a new
/// picture for each of its frames.
const GAP: Duration = Duration::from_millis(1000 / 15);
/// How often `alive` is sent on an idle desktop.
const ALIVE: Duration = Duration::from_secs(2);

/// The screen as last published. The pictures are shared with the viewers'
/// copies, not copied.
#[derive(Clone, Default)]
struct Screen {
    gen: u64,
    buf: Option<Arc<CellBuffer>>,
    images: Vec<ImagePlacement>,
    png: HashMap<u64, Arc<Vec<u8>>>,
}

struct State {
    screen: Screen,
    /// When pictures were last taken over.
    images_at: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static CHANGED: Condvar = Condvar::new();
static VIEWERS: AtomicUsize = AtomicUsize::new(0);
static WANT_FULL: AtomicBool = AtomicBool::new(false);
/// Raised by [`stop`]: viewers that began before it end.
static STOPS: AtomicUsize = AtomicUsize::new(0);

fn state() -> MutexGuard<'static, Option<State>> { STATE.lock().unwrap_or_else(|e| e.into_inner()) }

/// Whether anyone gets the desktop: one atomic load, so idle sessions pay nothing.
pub fn active() -> bool { VIEWERS.load(Ordering::SeqCst) > 0 }

/// True once after a viewer came: the render loop must publish the cells even
/// if the screen is unchanged.
pub fn take_want_full() -> bool { active() && WANT_FULL.swap(false, Ordering::SeqCst) }

/// The composited cells, whenever they changed.
pub fn publish_cells(buf: &CellBuffer) {
    if !active() { return; }
    let mut g = state();
    let st = g.get_or_insert_with(|| State { screen: Screen::default(), images_at: None });
    st.screen.buf = Some(Arc::new(buf.clone()));
    st.screen.gen += 1;
    CHANGED.notify_all();
}

/// The pictures of every frame, also an unchanged one: what came too soon after
/// the last is taken over with a later frame. `png` gives a picture's data.
pub fn publish_images(images: &[ImagePlacement], png: impl Fn(u64) -> Option<Vec<u8>>) {
    if !active() { return; }
    let mut g = state();
    let Some(st) = g.as_mut() else { return };
    if st.images_at.is_some_and(|t| t.elapsed() < GAP) { return; }
    let mut wanted: Vec<ImagePlacement> = images.iter().filter(|p| p.visible).cloned().collect();
    wanted.sort_by_key(|p| p.z.unwrap_or(0));
    if wanted == st.screen.images { return; }
    let mut data = HashMap::new();
    wanted.retain(|p| {
        if data.contains_key(&p.id) { return true; }
        let Some(bytes) = st.screen.png.get(&p.id).cloned().or_else(|| png(p.id).map(Arc::new)) else { return false };
        data.insert(p.id, bytes);
        true
    });
    st.images_at = Some(Instant::now());
    if wanted == st.screen.images { return; }
    st.screen.images = wanted;
    st.screen.png = data;
    st.screen.gen += 1;
    CHANGED.notify_all();
}

/// End every share (the red marker in the menubar).
pub fn stop() {
    STOPS.fetch_add(1, Ordering::SeqCst);
    CHANGED.notify_all();
}

/// What a viewer has.
#[derive(Default)]
struct Sent {
    cells: Option<Snapshot>,
    images: Vec<ImagePlacement>,
    ids: HashSet<u64>,
}

fn line(v: &serde_json::Value) -> String { format!("{v}\n") }

/// The lines that bring a viewer from `sent` to `screen`, pictures before the
/// cells that go with them.
fn lines_for(sent: &mut Sent, screen: &Screen) -> Vec<String> {
    let Some(buf) = screen.buf.clone() else { return Vec::new() };
    let cells = Snapshot { gen: screen.gen, buf };
    let mut out = events_for(sent.cells.as_ref(), &cells);
    let resized = out.first().is_some_and(|l| l.contains("\"hello\""));
    if resized {
        // A `hello` starts over: the pictures go again after it.
        *sent = Sent::default();
    }
    let mut pictures = Vec::new();
    if sent.images != screen.images {
        for p in &screen.images {
            if sent.ids.insert(p.id) {
                let png = screen.png.get(&p.id).map(|b| crate::kitty::b64(b)).unwrap_or_default();
                pictures.push(line(&serde_json::json!({"t":"image","id":p.id,"png":png})));
            }
        }
        sent.ids.retain(|id| screen.images.iter().any(|p| p.id == *id));
        let list: Vec<_> = screen.images.iter()
            .map(|p| serde_json::json!([p.id, p.rect.x, p.rect.y, p.rect.w, p.rect.h, p.src, p.z.unwrap_or(0)]))
            .collect();
        pictures.push(line(&serde_json::json!({"t":"place","list":list})));
        sent.images = screen.images.clone();
    }
    out.splice(usize::from(resized)..usize::from(resized), pictures);
    sent.cells = Some(cells);
    out
}

/// Write the desktop to `to` until that fails (the viewer left) or [`stop`].
/// Blocks: the control socket gives each viewer its own thread. `wake` makes
/// the render loop look at once.
pub fn serve(mut to: impl Write, wake: impl Fn()) {
    struct Viewer;
    impl Drop for Viewer {
        fn drop(&mut self) {
            if VIEWERS.fetch_sub(1, Ordering::SeqCst) == 1 {
                // The last one: the copy of the screen goes too.
                *state() = None;
            }
        }
    }
    let stops = STOPS.load(Ordering::SeqCst);
    VIEWERS.fetch_add(1, Ordering::SeqCst);
    let _viewer = Viewer;
    WANT_FULL.store(true, Ordering::SeqCst);
    wake();
    crate::dbg_log("share: started");
    let (mut sent, mut gen) = (Sent::default(), 0);
    // At once, so that the caller knows this daemon can do it.
    let mut lines = vec![line(&serde_json::json!({"t":"alive"}))];
    loop {
        for l in lines {
            if to.write_all(l.as_bytes()).is_err() {
                crate::dbg_log("share: the viewer left");
                return;
            }
        }
        if to.flush().is_err() { return; }
        std::thread::sleep(GAP);
        let since = Instant::now();
        let screen = {
            let mut g = state();
            loop {
                if STOPS.load(Ordering::SeqCst) != stops {
                    drop(g);
                    let _ = to.write_all(line(&serde_json::json!({"t":"status","state":"stopped"})).as_bytes());
                    crate::dbg_log("share: stopped");
                    return;
                }
                if let Some(st) = g.as_ref().filter(|st| st.screen.gen != gen) { break Some(st.screen.clone()); }
                if since.elapsed() >= ALIVE { break None; }
                g = CHANGED.wait_timeout(g, Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0;
            }
        };
        lines = match screen {
            Some(s) => {
                gen = s.gen;
                lines_for(&mut sent, &s)
            }
            None => vec![line(&serde_json::json!({"t":"alive"}))],
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::Cell;
    use crate::geometry::Rect;

    fn place(id: u64, x: i32, z: Option<i32>) -> ImagePlacement {
        ImagePlacement { id, rect: Rect::new(x, 0, 2, 1), cols: 2, rows: 1, visible: true, src: None, z, cells: false }
    }

    fn screen(gen: u64, buf: &CellBuffer, images: Vec<ImagePlacement>) -> Screen {
        let png = images.iter().map(|p| (p.id, Arc::new(vec![p.id as u8]))).collect();
        Screen { gen, buf: Some(Arc::new(buf.clone())), images, png }
    }

    fn kinds(lines: &[String]) -> Vec<String> {
        lines.iter().map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["t"].as_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn a_picture_goes_once_and_before_the_cells_around_it() {
        let mut sent = Sent::default();
        let mut buf = CellBuffer::new(4, 1);
        let l = lines_for(&mut sent, &screen(1, &buf, vec![place(7, 0, Some(-5))]));
        assert_eq!(kinds(&l), ["hello", "image", "place", "full", "cursor"]);
        assert!(l[1].contains("\"id\":7") && l[1].contains("\"png\":\"Bw==\""));
        assert!(l[2].contains("[7,0,0,2,1,null,-5]"), "{}", l[2]);
        // Moved: placed again, not sent again.
        assert_eq!(kinds(&lines_for(&mut sent, &screen(2, &buf, vec![place(7, 1, None)]))), ["place"]);
        // Only cells.
        buf.set(3, 0, Cell { ch: 'q', ..Cell::default() });
        assert_eq!(kinds(&lines_for(&mut sent, &screen(3, &buf, vec![place(7, 1, None)]))), ["diff"]);
        // Gone, then back: the viewer may have forgotten it.
        assert_eq!(kinds(&lines_for(&mut sent, &screen(4, &buf, vec![]))), ["place"]);
        assert_eq!(kinds(&lines_for(&mut sent, &screen(5, &buf, vec![place(7, 1, None)]))), ["image", "place"]);
        // A resize starts over, pictures too.
        let big = CellBuffer::new(6, 2);
        assert_eq!(kinds(&lines_for(&mut sent, &screen(6, &big, vec![place(7, 1, None)]))), ["hello", "image", "place", "full", "cursor"]);
    }

    /// One test owns the global state: two viewers, one that leaves, then a stop.
    #[test]
    fn viewers_get_the_screen_until_they_leave_or_are_stopped() {
        use std::io::{BufRead, BufReader};
        use std::os::unix::net::UnixStream;
        assert!(!active() && !take_want_full());
        publish_cells(&CellBuffer::new(2, 1));
        assert!(state().is_none(), "nobody looks: nothing is kept");
        let open = || {
            let (ours, theirs) = UnixStream::pair().unwrap();
            let t = std::thread::spawn(move || serve(theirs, || ()));
            (BufReader::new(ours), t)
        };
        let next = |r: &mut BufReader<UnixStream>| loop {
            let mut l = String::new();
            assert!(r.read_line(&mut l).unwrap() > 0, "ended");
            let k = kinds(&[l]).remove(0);
            if k != "alive" { return k; }
        };
        let (mut a, ta) = open();
        let (mut b, tb) = open();
        while VIEWERS.load(Ordering::SeqCst) < 2 { std::thread::yield_now(); }
        assert!(take_want_full());
        publish_cells(&CellBuffer::new(2, 1));
        publish_images(&[place(1, 0, None), ImagePlacement { visible: false, ..place(2, 0, None) }, place(3, 0, None)], |id| (id != 3).then(|| vec![1]));
        let mut got = Vec::new();
        while got.last().map(String::as_str) != Some("place") { got.push(next(&mut a)); }
        assert_eq!(got.iter().filter(|k| *k == "image").count(), 1, "not the hidden one, nor one without data");
        assert_eq!(next(&mut b), "hello");
        drop(a);
        ta.join().unwrap();
        assert!(active(), "the other one still looks");
        stop();
        while next(&mut b) != "status" {}
        tb.join().unwrap();
        assert!(!active() && state().is_none());
    }
}
