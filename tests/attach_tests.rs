//! End-to-end `attach -d` takeover and named sessions: real daemons in a temp
//! `XDG_RUNTIME_DIR`, driven by raw socket clients (no terminal needed).

mod common;

use common::{attach, Env};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// The STATE column of `name` in `ls` output ("" if not listed).
fn state_of(ls: &str, name: &str) -> String {
    ls.lines()
        .find(|l| l.split_whitespace().next() == Some(name))
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("")
        .to_string()
}

/// Read frames until one carries a `notice`, or EOF / timeout. Returns the notice.
fn read_notice(r: &mut BufReader<UnixStream>) -> Option<String> {
    let mut line = String::new();
    loop {
        line.clear();
        match r.read_line(&mut line) {
            Ok(0) | Err(_) => return None,
            Ok(_) => {
                let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
                if let Some(n) = v["notice"].as_str() {
                    return Some(n.to_string());
                }
            }
        }
    }
}

fn expect_frame(r: &mut BufReader<UnixStream>) {
    let mut line = String::new();
    assert!(r.read_line(&mut line).unwrap() > 0, "expected a frame");
    let v: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
    assert!(v.get("flags").is_some());
}

#[test]
fn second_attach_refused_and_dash_d_takes_over() {
    let env = Env::new("take");
    env.start("t1");
    let sock = env.sock("t1");

    let mut a = attach(&sock, false);
    expect_frame(&mut a);

    // Plain attach while A is attached: refused with a hint, A unaffected.
    let mut b = attach(&sock, false);
    let n = read_notice(&mut b).expect("refusal notice");
    assert!(n.contains("attach -d"), "{n}");
    expect_frame(&mut a);

    // attach -d: A is evicted with a notice, C is served.
    let mut c = attach(&sock, true);
    let n = read_notice(&mut a).expect("eviction notice");
    assert!(n.contains("another terminal took this session over") && n.contains("attach -c"), "{n}");
    expect_frame(&mut c);

    env.kill("t1");
}

#[test]
fn named_sessions_are_independent_and_listed() {
    let env = Env::new("named");
    env.start("s1");
    env.start("s2");
    assert_ne!(env.sock("s1"), env.sock("s2"));

    // Both can hold a client at once (different daemons).
    let mut a = attach(&env.sock("s1"), false);
    let mut b = attach(&env.sock("s2"), false);
    expect_frame(&mut a);
    expect_frame(&mut b);

    let text = env.ls();
    assert!(state_of(&text, "s1") == "attached" && state_of(&text, "s2") == "attached", "{text}");

    // Killing s1 leaves s2 alive.
    env.kill("s1");
    std::thread::sleep(Duration::from_millis(500));
    assert!(UnixStream::connect(env.sock("s1")).is_err());
    assert!(UnixStream::connect(env.sock("s2")).is_ok());
    env.kill("s2");
}

#[test]
fn invalid_session_name_is_rejected() {
    let env = Env::new("bad");
    let out = env.cmd("default").args(["-s", "a/b", "ls"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn ls_shows_detached_after_client_leaves_recoverable_after_daemon_exit_and_nothing_after_kill() {
    let env = Env::new("states");
    env.start("w");
    let mut a = attach(&env.sock("w"), false);
    expect_frame(&mut a);
    assert_eq!(state_of(&env.ls(), "w"), "attached");

    // Launcher > Exit equivalent: the client goes away, the session lives on.
    drop(a);
    let t = Instant::now();
    while state_of(&env.ls(), "w") != "detached" {
        assert!(t.elapsed() < Duration::from_secs(5), "never detached: {}", env.ls());
        std::thread::sleep(Duration::from_millis(100));
    }
    let text = env.ls();
    assert!(text.lines().any(|l| l.starts_with('w') && l.trim_end().ends_with('0')), "{text}");

    // Daemon gone, apphost alive: recoverable.
    let _ = env.cmd("w").arg("reload").output();
    let t = Instant::now();
    while state_of(&env.ls(), "w") != "recoverable" {
        assert!(t.elapsed() < Duration::from_secs(5), "never recoverable: {}", env.ls());
        std::thread::sleep(Duration::from_millis(100));
    }

    // Clean stop removes the sockets: not listed any more.
    env.kill("w");
    let t = Instant::now();
    while !state_of(&env.ls(), "w").is_empty() {
        assert!(t.elapsed() < Duration::from_secs(5), "still listed: {}", env.ls());
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn screensaver_command_lists_effects_and_rejects_bad_input() {
    let env = Env::new("saverargs");
    let out = env.cmd("default").args(["screensaver", "list"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("black") && text.contains("clock"), "{text}");
    let bad_effect = env.cmd("default").args(["screensaver", "on", "nope"]).output().unwrap();
    assert_eq!(bad_effect.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_effect.stderr).contains("black, clock"));
    let bad_mode = env.cmd("default").args(["screensaver", "sideways"]).output().unwrap();
    assert_eq!(bad_mode.status.code(), Some(2));
}

#[test]
fn screensaver_starts_over_the_control_socket_and_a_key_wakes_it() {
    let env = Env::new("saverwake");
    env.start("sv");
    let sock = env.sock("sv");
    let mut client = attach(&sock, false);
    expect_frame(&mut client);
    // Like the real client, keep reading frames.
    let mut writer = client.get_ref().try_clone().unwrap();
    client.get_ref().set_read_timeout(None).unwrap();
    std::thread::spawn(move || {
        let mut line = String::new();
        while matches!(client.read_line(&mut line), Ok(n) if n > 0) {
            line.clear();
        }
    });

    let out = env.cmd("sv").args(["screensaver", "on", "clock"]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let log_path = env.root.join("log/debug.log");
    let wait_for = |needle: &str| {
        let t = Instant::now();
        loop {
            let log = std::fs::read_to_string(&log_path).unwrap_or_default();
            if log.contains(needle) {
                return;
            }
            assert!(t.elapsed() < Duration::from_secs(5), "log never said {needle:?}:\n{log}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    wait_for("screensaver: on (clock)");

    // A key from the attached client ends it.
    writeln!(writer, r#"{{"Key":[97]}}"#).unwrap();
    wait_for("screensaver: off");
    env.kill("sv");
}

/// The longest name allowed: its sockets do not fit in `sessions/<name>` on macOS, and
/// not here either with this long a runtime directory.
#[test]
fn a_session_with_the_longest_name_starts_lists_and_stops() {
    let env = Env::new(&"long".repeat(6));
    let name = "n".repeat(32);
    env.start(&name);
    let mut a = attach(&env.sock(&name), false);
    expect_frame(&mut a);
    assert_eq!(state_of(&env.ls(), &name), "attached");
    env.kill(&name);
    let t = Instant::now();
    while !state_of(&env.ls(), &name).is_empty() {
        assert!(t.elapsed() < Duration::from_secs(5), "still listed: {}", env.ls());
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Input that arrives while the daemon leaves for a reload must not end the client: it starts
/// the new daemon and goes on.
#[test]
fn a_client_with_input_under_way_survives_a_reload() {
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    let env = Env::new("input");
    env.start("i");
    let pty = portable_pty::native_pty_system()
        .openpty(portable_pty::PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 })
        .unwrap();
    let plain = env.cmd("i");
    let mut cmd = portable_pty::CommandBuilder::new(plain.get_program());
    cmd.args(plain.get_args());
    for (k, v) in plain.get_envs() {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        }
    }
    cmd.env("TERM", "xterm-256color");
    let mut client = pty.slave.spawn_command(cmd).unwrap();
    drop(pty.slave);
    // The terminal shows what the client draws; nobody may block on it.
    let shown = Arc::new(Mutex::new(Vec::new()));
    let (mut out, copy) = (pty.master.try_clone_reader().unwrap(), shown.clone());
    std::thread::spawn(move || {
        let mut b = [0u8; 65536];
        while let Ok(n) = out.read(&mut b) {
            if n == 0 {
                break;
            }
            copy.lock().unwrap().extend_from_slice(&b[..n]);
        }
    });
    let attached = |client: &mut Box<dyn portable_pty::Child + Send + Sync>| {
        let t = Instant::now();
        while state_of(&env.ls(), "i") != "attached" {
            let ended = client.try_wait().unwrap();
            let text = String::from_utf8_lossy(&shown.lock().unwrap()).into_owned();
            let tail: String = text.chars().skip(text.chars().count().saturating_sub(200)).collect();
            assert!(ended.is_none(), "the client ended: {tail:?}");
            assert!(t.elapsed() < Duration::from_secs(20), "the client did not come back: {tail:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    attached(&mut client);

    let stop = Arc::new(AtomicBool::new(false));
    let (mut keys, done) = (pty.master.take_writer().unwrap(), stop.clone());
    let typist = std::thread::spawn(move || {
        while !done.load(Ordering::SeqCst) {
            let _ = keys.write_all(b"x");
            std::thread::sleep(Duration::from_millis(1));
        }
        keys
    });
    for _ in 0..3 {
        assert!(env.cmd("i").arg("reload").output().unwrap().status.success());
        // Until the old daemon has left, `ls` still shows the old state.
        std::thread::sleep(Duration::from_millis(300));
        attached(&mut client);
    }
    stop.store(true, Ordering::SeqCst);
    let _keys = typist.join().unwrap();
    env.kill("i");
    let _ = client.wait();
}
