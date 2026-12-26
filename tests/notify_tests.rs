//! Notifications from each source, through `SessionCore`, as cards and tray rows.

use std::time::{Duration, Instant};
use tetron_wm::config::Config;
use tetron_wm::geometry::Point;
use tetron_wm::mouse::{MouseAction, MouseButton, MouseInput};
use tetron_wm::notify::{Note, Urgency};
use tetron_wm::session::{ClientMsg, SessionCore};

const W: i32 = 100;
const H: i32 = 30;

fn core(cfg: Config) -> SessionCore {
    SessionCore::new(W, H, cfg)
}

fn send(c: &mut SessionCore, title: &str, body: &str) {
    let note = Note { title: title.into(), body: body.into(), ..Default::default() };
    c.apply(ClientMsg::Notify { note, pids: vec![] });
}

/// The screen cell of the first place `text` is drawn in any layer.
fn find(c: &SessionCore, text: &str) -> Option<Point> {
    let want: Vec<char> = text.chars().collect();
    for l in c.build_frame().layers.iter().rev() {
        for y in 0..l.buf.height() {
            let row: Vec<char> = (0..l.buf.width()).map(|x| l.buf.get(x, y).unwrap().ch).collect();
            if let Some(x) = row.windows(want.len()).position(|w| w == want) {
                return Some(Point::new(l.origin.x + x as i32, l.origin.y + y));
            }
        }
    }
    None
}

fn click(c: &mut SessionCore, p: Point) {
    c.apply(ClientMsg::MouseDown(p));
    c.apply(ClientMsg::MouseUp(p));
}

/// Tick until `ok` holds, as the daemon loop does.
fn until(c: &mut SessionCore, mut ok: impl FnMut(&mut SessionCore) -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        c.pump_app_events();
        if ok(c) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn launch(c: &mut SessionCore, name: &str, script: &str) {
    c.apply(ClientMsg::Launch { name: name.into(), command: "sh".into(), args: vec!["-c".into(), script.into()], cwd_prompt: false });
}

#[test]
fn a_card_shows_and_its_x_dismisses_it() {
    let mut c = core(Config::default());
    send(&mut c, "Backup finished", "42 files");
    assert!(find(&c, "Backup finished").is_some() && find(&c, "42 files").is_some());
    let p = find(&c, "Backup finished").unwrap();
    // The x sits on the title row, three cells from the card's right edge.
    click(&mut c, Point::new(W - 4, p.y));
    assert!(find(&c, "Backup finished").is_none());
}

#[test]
fn popups_off_keeps_only_the_list() {
    let mut c = core(Config { notify_popups: false, ..Config::default() });
    send(&mut c, "Quiet", "");
    assert!(find(&c, "Quiet").is_none());
}

#[test]
fn a_card_goes_after_its_time_and_a_critical_one_stays() {
    let mut c = core(Config { notify_secs: 1, ..Config::default() });
    send(&mut c, "Short", "");
    let note = Note { title: "Disk full".into(), urgency: Urgency::Critical, ..Default::default() };
    c.apply(ClientMsg::Notify { note, pids: vec![] });
    assert!(until(&mut c, |c| find(c, "Short").is_none()));
    assert!(find(&c, "Disk full").is_some());
}

#[test]
fn an_app_in_the_background_notifies_and_a_click_focuses_it() {
    let mut c = core(Config::default());
    launch(&mut c, "builder", "sleep 0.5; printf '\\033]777;notify;Build;all green\\007'; sleep 30");
    let builder = c.focused().unwrap();
    launch(&mut c, "other", "sleep 30");
    assert_ne!(c.focused(), Some(builder));
    assert!(until(&mut c, |c| find(c, "all green").is_some()), "the OSC reached a card");
    let p = find(&c, "all green").unwrap();
    click(&mut c, p);
    assert_eq!(c.focused(), Some(builder));
    assert!(find(&c, "all green").is_none());
    c.shutdown();
}

#[test]
fn the_focused_app_does_not_notify() {
    let mut c = core(Config::default());
    launch(&mut c, "self", "printf '\\033]9;looking at you\\007ready'; sleep 30");
    assert!(until(&mut c, |c| find(c, "ready").is_some()));
    for _ in 0..5 {
        c.pump_app_events();
    }
    assert!(find(&c, "looking at you").is_none());
    c.shutdown();
}

#[test]
fn a_press_on_a_card_never_reaches_the_mouse_app_below() {
    let mut c = core(Config::default());
    // Any mouse report the app gets is echoed back by the terminal line.
    launch(&mut c, "mouser", "printf '\\033[?1000h\\033[?1006hready'; cat");
    c.apply(ClientMsg::MaximizeFocused);
    assert!(until(&mut c, |c| find(c, "ready").is_some() && c.app_mouse_area().is_some()));
    send(&mut c, "Over the app", "");
    let p = find(&c, "Over the app").unwrap();
    assert!(c.app_mouse_area().unwrap().contains(p));
    for action in [MouseAction::Down, MouseAction::Up] {
        c.apply(ClientMsg::MouseInput(MouseInput { col: p.x, row: p.y, button: MouseButton::Left, action, mods: Default::default() }));
    }
    assert!(find(&c, "Over the app").is_none(), "the press opened the card");
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(300) {
        c.pump_app_events();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(find(&c, "[<0;").is_none(), "no mouse report was sent to the app");
    c.shutdown();
}

/// A private bus for one test; ended on drop.
struct Bus(std::process::Child, std::path::PathBuf);

impl Bus {
    /// `name` keeps the tests of this file, which share a process, apart.
    fn start(name: &str) -> Option<Bus> {
        let path = std::env::temp_dir().join(format!("twm-notify-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let child = std::process::Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--nopidfile", &format!("--address=unix:path={}", path.display())])
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok()?;
        let bus = Bus(child, path);
        for _ in 0..200 {
            if std::os::unix::net::UnixStream::connect(&bus.1).is_ok() {
                return Some(bus);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    fn cmd(&self, prog: &str, args: &[&str]) -> std::process::Command {
        let mut c = std::process::Command::new(prog);
        c.args(args).env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", self.1.display())).stdout(std::process::Stdio::piped());
        c
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_file(&self.1);
    }
}

#[test]
fn notify_send_reaches_a_card_and_hears_the_click() {
    let Some(bus) = Bus::start("send") else { return eprintln!("skipped: no dbus-daemon") };
    if std::process::Command::new("notify-send").arg("--version").output().is_err() {
        return eprintln!("skipped: no notify-send");
    }
    let mut c = core(Config::default());
    c.attach_notify_bus(tetron_wm::dbus::Service::start(bus.1.clone()));
    // Until the name is taken, notify-send fails: try again.
    let t = Instant::now();
    while !bus.cmd("notify-send", &["-a", "Mail", "New message", "from Ada"]).status().unwrap().success() {
        assert!(t.elapsed() < Duration::from_secs(10), "the service never came up");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(until(&mut c, |c| find(c, "Mail: New message").is_some() && find(c, "from Ada").is_some()));

    // --wait ends when the message is closed, which a click on the card does.
    let mut waiter = bus.cmd("notify-send", &["--wait", "Click me"]).spawn().unwrap();
    assert!(until(&mut c, |c| find(c, "Click me").is_some()));
    assert!(waiter.try_wait().unwrap().is_none());
    let p = find(&c, "Click me").unwrap();
    click(&mut c, p);
    let ended = until(&mut c, |_| waiter.try_wait().unwrap().is_some());
    let _ = waiter.kill();
    assert!(ended, "NotificationClosed reached the sender");
}

#[test]
fn a_replaced_message_keeps_one_card_and_a_withdrawn_one_stays_in_the_list() {
    let Some(bus) = Bus::start("replace") else { return eprintln!("skipped: no dbus-daemon") };
    if std::process::Command::new("gdbus").arg("help").output().is_err() {
        return eprintln!("skipped: no gdbus");
    }
    let mut c = core(Config::default());
    c.attach_notify_bus(tetron_wm::dbus::Service::start(bus.1.clone()));
    let call = |method: &str, args: &[&str]| {
        let m = format!("org.freedesktop.Notifications.{method}");
        let mut a = vec!["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", &m, "--"];
        a.extend(args);
        let o = bus.cmd("gdbus", &a).stderr(std::process::Stdio::null()).output().unwrap();
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let t = Instant::now();
    while call("GetServerInformation", &[]).is_none() {
        assert!(t.elapsed() < Duration::from_secs(10), "the service never came up");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(call("GetServerInformation", &[]).unwrap().contains("'tetron-wm'"));
    assert_eq!(call("GetCapabilities", &[]).unwrap(), "(['body', 'persistence', 'actions'],)");
    let hints = "{'urgency': <byte 2>, 'x': <(1, [1.5], {'a': <'b'>})>}";
    assert_eq!(call("Notify", &["app", "0", "", "Copy 10%", "", "[]", hints, "-1"]).unwrap(), "(uint32 1,)");
    assert_eq!(call("Notify", &["app", "1", "", "Copy 90%", "", "[]", hints, "-1"]).unwrap(), "(uint32 1,)");
    assert!(until(&mut c, |c| find(c, "Copy 90%").is_some()));
    assert!(find(&c, "Copy 10%").is_none());
    call("CloseNotification", &["1"]).unwrap();
    assert!(until(&mut c, |c| find(c, "Copy 90%").is_none()));
    c.apply(ClientMsg::NotifsOpen);
    assert!(find(&c, "Copy 90%").is_some(), "the row stays");
    c.apply(ClientMsg::TrayKey(tetron_wm::tray::TrayKey::Enter));
    c.apply(ClientMsg::NotifsOpen);
    assert!(find(&c, "Copy 90%").is_none(), "opened, so it is gone");
    assert!(find(&c, "(none)").is_some());
}

#[test]
fn the_list_opens_from_the_keyboard_and_shows_every_message() {
    let mut c = core(Config { notify_popups: false, ..Config::default() });
    c.apply(ClientMsg::NotifsOpen);
    assert!(find(&c, "(none)").is_some(), "it opens when it is empty too");
    c.apply(ClientMsg::NotifsOpen);
    assert!(!c.notifs_popover_open());

    for i in 0..40 {
        send(&mut c, &format!("message {i:02}"), "");
    }
    c.apply(ClientMsg::NotifsOpen);
    assert!(find(&c, "message 39").is_some() && find(&c, "message 00").is_none() && find(&c, "clear all").is_some());
    // Down reaches the oldest, and Enter on the row after it clears the list.
    for _ in 0..39 {
        c.apply(ClientMsg::TrayKey(tetron_wm::tray::TrayKey::Down));
    }
    assert!(find(&c, "message 00").is_some() && find(&c, "clear all").is_some());
    c.apply(ClientMsg::TrayKey(tetron_wm::tray::TrayKey::Down));
    c.apply(ClientMsg::TrayKey(tetron_wm::tray::TrayKey::Enter));
    c.apply(ClientMsg::NotifsOpen);
    assert!(find(&c, "(none)").is_some());
}
