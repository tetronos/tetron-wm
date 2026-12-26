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
    assert!(last.notice.is_some_and(|n| n.contains("took this session over")));
    env.kill("b");
}

/// Join as a guest. The daemon's desktop has the size of the host's terminal, 80x24.
fn watch(sock: &std::path::Path, name: &str, rejoin: bool) -> BufReader<UnixStream> {
    let mut s = UnixStream::connect(sock).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    writeln!(s, r#"{{"Resize":{{"w":60,"h":20,"view":{{"name":"{name}","from":"192.0.2.7","rejoin":{rejoin}}}}}}}"#).unwrap();
    BufReader::new(s)
}

fn say(r: &BufReader<UnixStream>, msg: &str) {
    writeln!(r.get_ref().try_clone().unwrap(), "{msg}").unwrap();
}

/// The next frame for which `f` gives something.
fn frame_with<T>(r: &mut BufReader<UnixStream>, what: &str, f: impl Fn(&FrameMsg) -> Option<T>) -> T {
    let t = Instant::now();
    let mut line = String::new();
    loop {
        line.clear();
        match r.read_line(&mut line) {
            Ok(n) if n > 0 => {}
            other => panic!("no {what}: {other:?}"),
        }
        if let Some(v) = f(&serde_json::from_str(line.trim()).expect("a frame")) {
            return v;
        }
        assert!(t.elapsed() < Duration::from_secs(40), "no {what}");
    }
}

fn notice(r: &mut BufReader<UnixStream>) -> String {
    frame_with(r, "notice", |f| f.notice.clone())
}

fn guests_seen(r: &mut BufReader<UnixStream>, n: usize) {
    frame_with(r, "guest count", |f| f.share.as_ref().filter(|s| s.guests == n).map(|_| ()));
}

/// Read and drop everything, as a client does that is not looked at.
fn keep_reading(mut r: BufReader<UnixStream>) {
    r.get_ref().set_read_timeout(None).unwrap();
    std::thread::spawn(move || {
        let mut line = String::new();
        while matches!(r.read_line(&mut line), Ok(n) if n > 0) {
            line.clear();
        }
    });
}

/// WMSHARE-001, WMSHARE-002: a guest sees the desktop, and nothing it sends changes it.
#[test]
fn a_guest_sees_the_desktop_and_can_not_touch_it() {
    let env = Env::new("guest");
    env.start("g");
    let sock = env.sock("g");
    let mut host = attach(&sock, false);
    let mut screen = Screen::default();
    screen.read_frame(&mut host);
    assert!(env.cmd("g").args(["launch", "sh", "-c", "echo READY; exec cat"]).output().unwrap().status.success());
    screen.read_until(&mut host, "READY");

    let mut guest = watch(&sock, "Anna", false);
    let mut seen = Screen::default();
    seen.read_until(&mut guest, "READY");
    assert_eq!(seen.desktop(), screen.desktop(), "the whole desktop, whatever the size of the guest");
    let role = |f: &FrameMsg| f.flags.role;
    // Everything here would change the session if it came from the host.
    for msg in [r#"{"Key":[122,122,122]}"#, r#"{"TypeText":{"text":"zzz"}}"#, r#""ToggleMenu""#, r#""CloseFocused""#, r#"{"SetTheme":"nord"}"#, r#"{"Resize":{"w":50,"h":10}}"#, r#""Reload""#, r#""Shutdown""#, r#"{"Control":"End"}"#, r#"{"Control":{"Remove":1}}"#] {
        say(&guest, msg);
    }
    std::thread::sleep(Duration::from_millis(500));
    say(&host, r#"{"Key":[104,101,121,13]}"#);
    screen.read_until(&mut host, "hey");
    seen.read_until(&mut guest, "hey");
    assert!(!screen.desktop().contains("zzz"), "{}", screen.desktop());
    assert_eq!(seen.desktop(), screen.desktop());
    // The marker, and who is who.
    let marker = |s: &Screen| s.row(0).contains("ANNA WATCHING") || s.row(0).contains("1 WATCHING");
    assert!(marker(&screen), "{}", screen.row(0));
    say(&host, r#"{"MouseMove":{"x":5,"y":5}}"#);
    assert_eq!(frame_with(&mut host, "role", role), tetron_wm::protocol::ClientRole::Controller);
    assert_eq!(frame_with(&mut guest, "role", role), tetron_wm::protocol::ClientRole::GuestViewing);
    let ls = env.ls();
    assert!(ls.lines().any(|l| l.split_whitespace().collect::<Vec<_>>() == ["g", "attached", "1", "1"]), "{ls}");
    let log = std::fs::read_to_string(env.root.join("log/debug.log")).unwrap();
    assert!(log.contains("share: Anna joined from 192.0.2.7"), "{log}");
    env.kill("g");
    assert!(notice(&mut guest).contains("shut down"));
}

/// The clipboard, a system switch and dictation never go to a guest.
#[test]
fn a_copy_of_the_host_does_not_reach_a_guest() {
    let env = Env::new("clip");
    env.start("c");
    let sock = env.sock("c");
    let mut host = attach(&sock, false);
    Screen::default().read_frame(&mut host);
    let mut guest = watch(&sock, "", false);
    guests_seen(&mut guest, 1);
    // An app stores to the clipboard, then prints.
    assert!(env.cmd("c").args(["launch", "sh", "-c", r"printf '\033]52;c;c2VjcmV0\007'; echo COPIED; exec cat"]).output().unwrap().status.success());
    assert_eq!(frame_with(&mut host, "clipboard", |f| f.clipboard.clone()), "secret");
    let mut seen = Screen::default();
    let mut line = String::new();
    while !seen.desktop().contains("COPIED") {
        line.clear();
        assert!(guest.read_line(&mut line).expect("a frame") > 0);
        let f: FrameMsg = serde_json::from_str(line.trim()).unwrap();
        assert!(f.clipboard.is_none());
        seen.apply(f);
    }
    env.kill("c");
}

/// Who may join: only with a host, at most eight, and the host can end a visit.
#[test]
fn guests_need_a_host_and_the_host_can_remove_them() {
    let env = Env::new("limit");
    env.start("l");
    let sock = env.sock("l");
    assert!(notice(&mut watch(&sock, "early", false)).contains("nobody uses this session"));
    let mut host = attach(&sock, false);
    Screen::default().read_frame(&mut host); // the host is in before the guests knock
    let mut guests: Vec<_> = (0..8).map(|i| watch(&sock, &format!("g{i}"), false)).collect();
    guests_seen(&mut host, 8);
    assert!(notice(&mut watch(&sock, "ninth", false)).contains("as many guests"));

    // Not over the control socket, where any program in a window could send it.
    assert!(env.cmd("l").args(["msg", r#"{"Control":"End"}"#]).output().unwrap().status.success());
    say(&host, r#"{"Control":{"Remove":3}}"#);
    guests_seen(&mut host, 7);
    // The host is client 1, so 3 is the second guest that joined; they join in any order.
    let ended = guests.iter_mut().map(|g| {
        g.get_ref().set_read_timeout(Some(Duration::from_millis(300))).unwrap();
        let mut line = String::new();
        let mut ended = false;
        while matches!({ line.clear(); g.read_line(&mut line) }, Ok(n) if n > 0) {
            ended |= line.contains("the host ended your visit");
        }
        ended
    });
    assert_eq!(ended.filter(|e| *e).count(), 1);
    say(&host, r#"{"Control":"End"}"#);
    frame_with(&mut host, "end of sharing", |f| f.share.is_none().then_some(()));
    env.kill("l");
}

/// WMSHARE-006: a lost host connection, a new host, `attach -c`, and a host that detaches.
#[test]
fn guests_stay_when_the_host_drops_and_go_when_it_detaches() {
    let env = Env::new("grace");
    env.start("r");
    let sock = env.sock("r");
    let mut host = attach(&sock, false);
    Screen::default().read_frame(&mut host);
    let mut guest = watch(&sock, "Ben", false);
    guests_seen(&mut host, 1);

    drop(host); // no Leave: the connection is lost
    let left = frame_with(&mut guest, "time left", |f| f.share.as_ref().and_then(|s| s.host_away));
    assert!((50..=60).contains(&left), "{left}");
    assert!(notice(&mut watch(&sock, "late", false)).contains("away"));

    // A plain attach is the host again, the guest sees it.
    let mut host = attach(&sock, false);
    guests_seen(&mut host, 1);
    frame_with(&mut guest, "host is back", |f| f.share.as_ref().filter(|s| s.host_away.is_none()).map(|_| ()));

    // Another client takes control: the guest stays. The old host never said that it can
    // watch, as before 0.15.57, so it goes.
    let mut second = attach_as(&sock, "Dora", (80, 24), "-c");
    assert!(notice(&mut host).contains("took this session over"));
    guests_seen(&mut second, 1);
    say(&second, r#"{"Resize":{"w":90,"h":30}}"#);
    frame_with(&mut guest, "the new size", |f| f.share.as_ref().filter(|s| (s.w, s.h) == (90, 30)).map(|_| ()));

    say(&second, r#"{"Control":"Leave"}"#);
    assert!(notice(&mut guest).contains("host left"));
    env.kill("r");
}

/// After a reload the guest may be back before the host.
#[test]
fn a_guest_comes_back_after_a_reload_and_waits_for_the_host() {
    let env = Env::new("reload");
    env.start("v");
    let sock = env.sock("v");
    let mut host = attach(&sock, false);
    Screen::default().read_frame(&mut host);
    let mut guest = watch(&sock, "Cleo", false);
    guests_seen(&mut host, 1);
    assert!(env.cmd("v").arg("reload").output().unwrap().status.success());
    for r in [&mut host, &mut guest] {
        frame_with(r, "reload flag", |f| f.flags.reload.then_some(()));
    }
    let t = Instant::now();
    while UnixStream::connect(&sock).is_ok() {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
    env.start("v");
    let mut guest = watch(&sock, "Cleo", true);
    std::thread::sleep(Duration::from_millis(300));
    let mut host = attach(&sock, false);
    guests_seen(&mut host, 1);
    guests_seen(&mut guest, 1);
    env.kill("v");
}

/// WMSHARE-005 with guests: one that does not read delays neither the host nor other guests.
#[test]
fn a_guest_that_does_not_read_delays_nobody() {
    let env = Env::new("lazy");
    env.start("z");
    let sock = env.sock("z");
    let mut host = attach(&sock, false);
    Screen::default().read_frame(&mut host);
    let mut lazy = watch(&sock, "lazy", false);
    let mut good = watch(&sock, "good", false);
    guests_seen(&mut host, 2);
    let script = "i=0; while [ $i -lt 200 ]; do seq -f \"$i-%.0f-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" 20; i=$((i+1)); sleep 0.01; done; echo ALL-DONE; exec sleep 600";
    assert!(env.cmd("z").args(["launch", "sh", "-c", script]).output().unwrap().status.success());
    keep_reading(host);
    let (mut a, mut b) = (Screen::default(), Screen::default());
    a.read_until(&mut good, "ALL-DONE");
    b.read_until(&mut lazy, "ALL-DONE");
    assert_eq!(a.desktop(), b.desktop());
    env.kill("z");
}

/// WMSHARE-003: the wallpaper becomes a real picture when a terminal that can show it joins.
/// Each client gets the picture once, and the host, who has no graphics, a full frame to draw
/// it as blocks. When that guest leaves, everything is as before.
#[test]
fn a_guest_with_graphics_brings_pictures_to_everyone() {
    let env = Env::new("pics");
    env.start("p");
    let sock = env.sock("p");
    let mut host = attach(&sock, false);
    say(&host, r#"{"Caps":{"packed_cells":true}}"#);
    let mut screen = Screen::default();
    screen.read_frame(&mut host);
    let mut plain = watch(&sock, "plain", false);
    say(&plain, r#"{"Caps":{"packed_cells":true}}"#);
    guests_seen(&mut plain, 1);

    let mut kitty = watch(&sock, "kitty", false);
    say(&kitty, r#"{"Caps":{"packed_cells":true,"kitty_graphics":true,"image_layers":true,"cell_px":[8,16]}}"#);
    // A debug build takes seconds to scale the picture.
    for r in [&host, &plain, &kitty] {
        r.get_ref().set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    }
    let wall = |f: &FrameMsg| f.images.iter().find(|p| p.z.is_some()).map(|p| p.id);
    for (who, r) in [("kitty", &mut kitty), ("host", &mut host), ("plain", &mut plain)] {
        let (clear, data) = frame_with(r, who, |f| wall(f).map(|id| (f.clear, f.image_data.iter().filter(|b| b.id == id).count())));
        assert_eq!(data, 1, "{who}: the bytes come with the placement");
        assert!(clear || who == "kitty", "{who}: starts over to draw blocks");
    }
    say(&host, r#"{"MouseMove":{"x":9,"y":9}}"#);
    let again = frame_with(&mut kitty, "next frame", |f| f.cursor.filter(|p| p.x == 9).map(|_| f.image_data.len()));
    assert_eq!(again, 0);

    drop(kitty);
    frame_with(&mut host, "cells again", |f| (f.clear && wall(f).is_none()).then_some(()));
    env.kill("p");
}

/// Attach like the real client, which says who it is and can watch later. `how`: "", "-d"
/// or "-c".
fn attach_as(sock: &std::path::Path, name: &str, size: (i32, i32), how: &str) -> BufReader<UnixStream> {
    let mut s = UnixStream::connect(sock).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let (w, h) = size;
    let (takeover, keep) = (!how.is_empty(), how == "-c");
    writeln!(s, r#"{{"Resize":{{"w":{w},"h":{h},"takeover":{takeover},"taker":{{"keep":{keep},"name":"{name}"}}}}}}"#).unwrap();
    let r = BufReader::new(s);
    say(&r, &format!(r#"{{"Control":{{"Here":{{"name":"{name}","from":""}}}}}}"#));
    r
}

/// Wait until a client has this role on a desktop of this size. The first such frame has to
/// start over, because the size and the owner of the screen changed.
fn becomes(r: &mut BufReader<UnixStream>, role: tetron_wm::protocol::ClientRole, size: (i32, i32)) {
    frame_with(r, &format!("{role:?} at {size:?}"), |f| {
        let share = f.share.as_ref()?;
        (f.flags.role == Some(role) && (share.w, share.h) == size).then_some(())
    });
}

/// WMSHARE-004: `attach -c` leaves the old terminal watching, which can take control back.
#[test]
fn control_moves_with_attach_c_and_back() {
    use tetron_wm::protocol::ClientRole::{Controller, GuestViewing, HostViewing};
    let env = Env::new("move");
    env.start("m");
    let sock = env.sock("m");
    let mut anna = attach_as(&sock, "Anna", (80, 24), "");
    let mut screen = Screen::default();
    screen.read_frame(&mut anna);
    let mut guest = watch(&sock, "Gus", false);
    guests_seen(&mut anna, 1);
    let typed = env.root.join("typed");
    let script = format!("echo READY; while read l; do echo \"$l\" >> {}; done", typed.display());
    assert!(env.cmd("m").args(["launch", "sh", "-c", &script]).output().unwrap().status.success());
    screen.read_until(&mut anna, "READY");

    let mut ben = attach_as(&sock, "Ben", (100, 30), "-c");
    becomes(&mut ben, Controller, (100, 30));
    becomes(&mut anna, HostViewing, (100, 30));
    becomes(&mut guest, GuestViewing, (100, 30));
    let who = frame_with(&mut anna, "who has control", |f| f.share.as_ref().and_then(|s| s.controller.clone()));
    assert_eq!(who, "Ben");

    // Only the client in control types. "x" + Enter, "y" + Enter.
    say(&anna, r#"{"Key":[120,13]}"#);
    say(&guest, r#"{"Control":"Take"}"#);
    say(&ben, r#"{"Key":[121,13]}"#);
    let until_typed = |want: &str| {
        let t = Instant::now();
        while std::fs::read_to_string(&typed).unwrap_or_default() != want {
            assert!(t.elapsed() < Duration::from_secs(5), "{:?} is not {want:?}", std::fs::read_to_string(&typed));
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    until_typed("y\n");

    // Anna takes it back: her size again, and Ben watches. The guest could not.
    say(&anna, r#"{"Control":"Take"}"#);
    becomes(&mut anna, Controller, (80, 24));
    becomes(&mut ben, HostViewing, (80, 24));
    let who = frame_with(&mut ben, "who has control", |f| f.share.as_ref().and_then(|s| s.controller.clone()));
    assert_eq!(who, "Anna");
    say(&ben, r#"{"Key":[122,13]}"#);
    say(&anna, r#"{"Key":[119,13]}"#);
    until_typed("y\nw\n");

    // A viewer changes its size meanwhile; that is the size when it gets control.
    say(&ben, r#"{"Resize":{"w":90,"h":28}}"#);
    say(&anna, r#"{"Control":"Leave"}"#);
    becomes(&mut ben, Controller, (90, 28));
    guests_seen(&mut guest, 1);

    // The last one that may have control leaves: now the visit ends.
    say(&ben, r#"{"Control":"Leave"}"#);
    assert!(notice(&mut guest).contains("host left"));
    env.kill("m");
}

/// WMSHARE-004, WMSHARE-006: the connection of the client in control drops, and the menu
/// entry Exit of the client in control.
#[test]
fn a_client_that_had_control_takes_over_from_a_lost_one() {
    use tetron_wm::protocol::ClientRole::{Controller, HostViewing};
    let env = Env::new("lost");
    env.start("l");
    let sock = env.sock("l");
    let mut anna = attach_as(&sock, "Anna", (80, 24), "");
    Screen::default().read_frame(&mut anna);
    let mut ben = attach_as(&sock, "Ben", (100, 30), "-c");
    becomes(&mut anna, HostViewing, (100, 30));
    becomes(&mut ben, Controller, (100, 30));
    drop(ben);
    frame_with(&mut anna, "time left", |f| f.share.as_ref().and_then(|s| s.host_away));
    say(&anna, r#"{"Control":"Take"}"#);
    // Nobody watches any more, so there is no share information in her frames.
    frame_with(&mut anna, "control", |f| (f.flags.role == Some(Controller) && f.clear).then_some(()));

    // The menubar's Exit detaches the one in control only.
    let mut ben = attach_as(&sock, "Ben", (100, 30), "-c");
    becomes(&mut anna, HostViewing, (100, 30));
    say(&ben, r#"{"Launch":{"name":"Detach","command":"@exit","args":[]}}"#);
    say(&ben, r#""PowerKeyConfirm""#);
    frame_with(&mut ben, "detach", |f| f.flags.detach.then_some(()));
    frame_with(&mut anna, "control", |f| (f.flags.role == Some(Controller) && f.clear).then_some(()));
    env.kill("l");
}

/// After a reload the one that had control before comes back as a viewer, also when it is
/// the first one there; and it is the host when the other one stays away.
#[test]
fn after_a_reload_the_one_who_watched_watches_again() {
    use tetron_wm::protocol::ClientRole::{Controller, HostViewing};
    let env = Env::new("again");
    env.start("a");
    let sock = env.sock("a");
    let back = |rejoin: bool| {
        let mut s = UnixStream::connect(&sock).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
        writeln!(s, r#"{{"Resize":{{"w":80,"h":24,"view":{{"name":"Anna","had_control":true,"rejoin":{rejoin}}}}}}}"#).unwrap();
        BufReader::new(s)
    };
    let mut anna = back(true);
    std::thread::sleep(Duration::from_millis(300));
    let mut ben = attach_as(&sock, "Ben", (100, 30), "");
    becomes(&mut ben, Controller, (100, 30));
    becomes(&mut anna, HostViewing, (100, 30));
    say(&anna, r#"{"Control":"Leave"}"#);
    say(&ben, r#"{"Control":"Leave"}"#);
    drop((anna, ben));
    std::thread::sleep(Duration::from_millis(300));

    let role = |f: &FrameMsg| (f.flags.role == Some(Controller)).then_some(());
    let t = Instant::now();
    frame_with(&mut back(true), "control after the wait", role);
    assert!(t.elapsed() > Duration::from_secs(8));
    std::thread::sleep(Duration::from_millis(300));
    // Back from a system switch, with nobody here: no wait.
    let t = Instant::now();
    frame_with(&mut back(false), "control at once", role);
    assert!(t.elapsed() < Duration::from_secs(3));
    env.kill("a");
}

/// WMSHARE-004: `attach -d` detaches everybody else: the terminal in control, one that had it,
/// and guests. Each one learns who took over.
#[test]
fn attach_d_detaches_everybody_else() {
    use tetron_wm::protocol::ClientRole::{Controller, HostViewing};
    let env = Env::new("close");
    env.start("c");
    let sock = env.sock("c");
    let mut anna = attach_as(&sock, "Anna", (80, 24), "");
    Screen::default().read_frame(&mut anna);
    let mut guest = watch(&sock, "Gus", false);
    guests_seen(&mut anna, 1);
    let mut ben = attach_as(&sock, "Ben", (90, 28), "-c");
    becomes(&mut anna, HostViewing, (90, 28));
    becomes(&mut ben, Controller, (90, 28));

    let mut cleo = attach_as(&sock, "Cleo", (100, 30), "-d");
    for (who, r) in [("Anna", &mut anna), ("Ben", &mut ben)] {
        let text = notice(r);
        assert!(text.contains("Cleo took this session over") && text.contains("attach -c -s c"), "{who}: {text}");
        let mut rest = String::new();
        while r.read_line(&mut rest).expect("the connection closes") > 0 {}
    }
    let text = notice(&mut guest);
    assert!(text.contains("Cleo took this session over") && !text.contains("attach -c"), "a guest can not take control: {text}");
    // She is alone: no share information in her frames.
    frame_with(&mut cleo, "control alone", |f| (f.flags.role == Some(Controller) && f.clear && f.share.is_none()).then_some(()));
    // And a guest may come again.
    let mut again = watch(&sock, "Gus", false);
    guests_seen(&mut cleo, 1);
    becomes(&mut again, tetron_wm::protocol::ClientRole::GuestViewing, (100, 30));
    env.kill("c");
}
