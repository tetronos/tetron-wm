//! What the end-to-end tests share: real daemons in a runtime directory of their own,
//! driven by raw socket clients (no terminal needed).
#![allow(dead_code)] // no test file uses all of it

use std::io::{BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_tetron-wm");

pub struct Env {
    pub root: PathBuf,
    started: std::cell::RefCell<Vec<String>>,
}

impl Env {
    pub fn new(tag: &str) -> Env {
        // Not temp_dir(): on macOS that is 49 bytes long, and a socket path holds 103.
        let root = Path::new("/tmp").join(format!("twm-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Env { root, started: Default::default() }
    }

    pub fn cmd(&self, session: &str) -> Command {
        let mut c = Command::new(BIN);
        c.env("XDG_RUNTIME_DIR", &self.root)
            .env("HOME", &self.root)
            .env("XDG_CONFIG_HOME", self.root.join("cfg"))
            .env("XDG_DATA_HOME", self.root.join("data"))
            .env("TETRON_WM_LOG_DIR", self.root.join("log"))
            .env("TETRON_WM_SESSION", session)
            .stdin(Stdio::null());
        c
    }

    pub fn sock(&self, session: &str) -> PathBuf {
        let base = self.root.join(format!("tetron-wm-{}", std::env::var("USER").unwrap_or_else(|_| "user".into())));
        tetron_wm::protocol::session_dir_in(&base, session).join("daemon.sock")
    }

    pub fn start(&self, session: &str) {
        // The daemon runs until `kill`; keep the handle so the child is reaped.
        let child = self.cmd(session).arg("--daemon").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        std::mem::forget(child);
        self.started.borrow_mut().push(session.into());
        let sock = self.sock(session);
        let t = Instant::now();
        while UnixStream::connect(&sock).is_err() {
            assert!(t.elapsed() < Duration::from_secs(10), "daemon {session} did not start");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn ls(&self) -> String {
        let out = self.cmd("default").arg("ls").output().unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    pub fn kill(&self, session: &str) {
        let _ = self.cmd(session).arg("kill").output();
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        // A failed test leaves no daemon or apphost behind.
        for s in self.started.take() {
            self.kill(&s);
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub fn attach(sock: &Path, takeover: bool) -> BufReader<UnixStream> {
    let mut s = UnixStream::connect(sock).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    writeln!(s, r#"{{"Resize":{{"w":80,"h":24,"takeover":{takeover}}}}}"#).unwrap();
    BufReader::new(s)
}
