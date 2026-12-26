//! Several terminals on one session (WMSHARE-*), with real daemons and raw socket clients.

mod common;

use common::{attach, Env};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};
use tetron_wm::protocol::FrameMsg;

/// What a client's terminal shows, built from the frames it reads.
#[derive(Default)]
struct Screen(HashMap<(i32, i32), char>);

impl Screen {
    fn apply(&mut self, mut msg: FrameMsg) {
        if msg.clear {
            self.0.clear();
        }
        tetron_wm::protocol::unpack_spans(&msg.spans, &mut msg.changes);
        for c in msg.changes {
            self.0.insert((c.x, c.y), c.cell.ch);
        }
    }

    fn row(&self, y: i32) -> String {
        (0..80).map(|x| self.0.get(&(x, y)).copied().unwrap_or(' ')).collect::<String>().trim_end().to_string()
    }

    /// Everything below the menubar, which has a clock.
    fn desktop(&self) -> String {
        (1..24).map(|y| self.row(y) + "\n").collect()
    }

    fn read_frame(&mut self, r: &mut BufReader<UnixStream>) {
        let mut line = String::new();
        match r.read_line(&mut line) {
            Ok(0) => panic!("the daemon closed the connection:\n{}", self.desktop()),
            Ok(_) => self.apply(serde_json::from_str(line.trim()).expect("a frame")),
            Err(e) => panic!("no frame ({e}):\n{}", self.desktop()),
        }
    }

    /// Read frames until the desktop contains `text`. Returns how many it took.
    fn read_until(&mut self, r: &mut BufReader<UnixStream>, text: &str) -> usize {
        let t = Instant::now();
        let mut n = 0;
        while !self.desktop().contains(text) {
            assert!(t.elapsed() < Duration::from_secs(20), "{text:?} never came:\n{}", self.desktop());
            self.read_frame(r);
            n += 1;
        }
        n
    }
}

/// WMSHARE-005: the session goes on while a client does not read, and the client has the
/// newest screen, not the backlog, when it reads again.
#[test]
fn a_client_that_stops_reading_holds_nothing_up_and_catches_up() {
    let env = Env::new("slow");
    env.start("s");
    let sock = env.sock("s");
    let mut slow = attach(&sock, false);
    // The daemon knows the size now, so the window will fit.
    let mut screen = Screen::default();
    screen.read_frame(&mut slow);

    // About 400 screens of text that change completely, far more than the socket holds,
    // then a mark. The app also leaves a file, so its progress shows without any frame.
    let done = env.root.join("done");
    let script = format!(
        "i=0; while [ $i -lt 400 ]; do seq -f \"$i-%.0f-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" 20; i=$((i+1)); sleep 0.01; done; echo; echo ALL-DONE; touch {}; exec sleep 600",
        done.display()
    );
    assert!(env.cmd("s").args(["launch", "sh", "-c", &script]).output().unwrap().status.success());
    let t = Instant::now();
    while !done.exists() {
        assert!(t.elapsed() < Duration::from_secs(30), "the app was held up by a client that does not read");
        std::thread::sleep(Duration::from_millis(50));
    }

    // The daemon still takes input from that client: a key ends the screensaver.
    let log = env.root.join("log/debug.log");
    let wait_for = |needle: &str| {
        let t = Instant::now();
        while !std::fs::read_to_string(&log).unwrap_or_default().contains(needle) {
            assert!(t.elapsed() < Duration::from_secs(5), "the log never said {needle:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    assert!(env.cmd("s").args(["screensaver", "on", "clock"]).output().unwrap().status.success());
    wait_for("screensaver: on (clock)");
    writeln!(slow.get_ref().try_clone().unwrap(), r#"{{"Key":[97]}}"#).unwrap();
    wait_for("screensaver: off");

    // Now it reads: few frames, because the ones it missed were never queued.
    let frames = screen.read_until(&mut slow, "ALL-DONE");
    assert!(frames < 200, "read {frames} frames, so old ones were queued");

    // And it shows what a client that starts with a full frame shows.
    let mut fresh = attach(&sock, true);
    let mut full = Screen::default();
    full.read_until(&mut fresh, "ALL-DONE");
    assert_eq!(screen.desktop(), full.desktop());
    env.kill("s");
}

/// The notice of a takeover reaches a client that is behind.
#[test]
fn the_last_message_reaches_a_client_that_is_behind() {
    let env = Env::new("behind");
    env.start("b");
    let sock = env.sock("b");
    let mut old = attach(&sock, false);
    Screen::default().read_frame(&mut old);
    let script = "i=0; while :; do seq -f \"$i-%.0f-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" 20; i=$((i+1)); sleep 0.01; done";
    assert!(env.cmd("b").args(["launch", "sh", "-c", script]).output().unwrap().status.success());
    std::thread::sleep(Duration::from_secs(3));

    // The new client is served at once, although the old one has not read anything.
    let mut new = attach(&sock, true);
    Screen::default().read_until(&mut new, "-xxxx");

    let (mut line, mut last) = (String::new(), String::new());
    while old.read_line(&mut line).expect("frames until the connection closes") > 0 {
        last = std::mem::take(&mut line);
    }
    let last: FrameMsg = serde_json::from_str(last.trim()).unwrap();
    assert!(last.notice.is_some_and(|n| n.contains("another client")));
    env.kill("b");
}
