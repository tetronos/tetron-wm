//! `org.freedesktop.Notifications` on the session bus, so notify-send, libnotify
//! programs and browsers reach the desktop.
//!
//! Our own small client, because the service needs four methods and two
//! signals: the crates for this either bring an async runtime or link libdbus.
//! Protocol: <https://dbus.freedesktop.org/doc/dbus-specification.html>, service:
//! <https://specifications.freedesktop.org/notification-spec/latest/>.
//!
//! The thread waits in the bus's queue when another program owns the name and
//! never takes it over. It answers each call itself and hands the message to
//! the session through a channel.

use crate::notify::{Note, Urgency};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const BUS: &str = "org.freedesktop.DBus";
/// Larger messages are read and dropped. Pictures ride in hints, so they are big.
const MAX_MSG: usize = 16 << 20;
/// Messages waiting for the session (nobody attached); more are dropped.
const QUEUE: usize = 64;
/// Wait before connecting again after the bus went away or was never there.
const RETRY: Duration = Duration::from_secs(60);

/// What other programs asked for.
#[derive(Debug, PartialEq)]
pub enum Event {
    Notify {
        id: u32,
        note: Note,
        /// Remove it from the list too when its card goes.
        transient: bool,
        /// The sender wants to hear about a click.
        wants_click: bool,
        /// The sender's process and its parents, to find its window.
        pids: Vec<u32>,
    },
    /// The sender withdrew a message.
    Close(u32),
}

/// Why a message went away, in the numbers of the specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    Expired = 1,
    Dismissed = 2,
    ByCall = 3,
}

type Writer = Arc<Mutex<Option<UnixStream>>>;

/// The running service: events in, signals out.
pub struct Service {
    pub events: mpsc::Receiver<Event>,
    out: Writer,
}

static SERIAL: AtomicU32 = AtomicU32::new(1);

impl Service {
    /// Start the thread that serves the bus at socket `path`.
    pub fn start(path: std::path::PathBuf) -> Service {
        let (tx, events) = mpsc::sync_channel(QUEUE);
        let out: Writer = Arc::default();
        let o = out.clone();
        std::thread::spawn(move || {
            let mut next_id = 1;
            let mut said = String::new();
            loop {
                let end = match serve(&path, &o, &tx, &mut next_id) {
                    Ok(()) => return, // the session is gone
                    Err(e) => e.to_string(),
                };
                *lock(&o) = None;
                // The same failure every minute is one line in the log.
                if end != said {
                    crate::log_warn(&format!("dbus: {}: {end}; trying again every {}s", path.display(), RETRY.as_secs()));
                    said = end;
                }
                std::thread::sleep(RETRY);
            }
        });
        Service { events, out }
    }

    /// Tell the sender its message was clicked.
    pub fn clicked(&self, id: u32) {
        let mut b = Out::default();
        b.u32(id);
        b.str("default");
        self.signal("ActionInvoked", "us", b);
    }

    pub fn closed(&self, id: u32, why: Closed) {
        let mut b = Out::default();
        b.u32(id);
        b.u32(why as u32);
        self.signal("NotificationClosed", "uu", b);
    }

    fn signal(&self, member: &str, sig: &str, body: Out) {
        let m = message(4, &[(1, 'o', PATH), (2, 's', NAME), (3, 's', member), (8, 'g', sig)], None, body);
        if let Some(s) = lock(&self.out).as_mut() {
            let _ = s.write_all(&m);
        }
    }
}

fn lock(w: &Writer) -> std::sync::MutexGuard<'_, Option<UnixStream>> {
    w.lock().unwrap_or_else(|e| e.into_inner())
}

/// The session bus socket: `DBUS_SESSION_BUS_ADDRESS`, else the one systemd
/// makes in the runtime directory (a login over ssh may not set the variable).
pub fn session_bus() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().as_deref().and_then(socket_of) {
        return Some(p);
    }
    let p = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("bus");
    p.exists().then_some(p)
}

/// The path of the first `unix:path=` address in a `;` separated list.
fn socket_of(addr: &str) -> Option<std::path::PathBuf> {
    let path = addr.split(';').find_map(|a| a.strip_prefix("unix:")?.split(',').find_map(|kv| kv.strip_prefix("path=")))?;
    // Bytes outside a small set are written %XX.
    let (mut out, b, mut i) = (Vec::new(), path.as_bytes(), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    use std::os::unix::ffi::OsStringExt;
    Some(std::ffi::OsString::from_vec(out).into())
}

/// Serve one connection. `Ok` when the session no longer listens.
fn serve(path: &std::path::Path, out: &Writer, tx: &mpsc::SyncSender<Event>, next_id: &mut u32) -> std::io::Result<()> {
    let mut s = UnixStream::connect(path)?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    authenticate(&mut s)?;
    s.set_read_timeout(None)?;
    *lock(out) = Some(s.try_clone()?);
    let send = |m: Vec<u8>| match lock(out).as_mut() {
        Some(w) => w.write_all(&m),
        None => Err(std::io::ErrorKind::NotConnected.into()),
    };
    send(bus_call("Hello", "", Out::default()).1)?;
    let mut b = Out::default();
    b.str(NAME);
    b.u32(0); // wait in the queue, replace nobody
    let (name_serial, m) = bus_call("RequestName", "su", b);
    send(m)?;

    let mut waiting: VecDeque<Msg> = VecDeque::new();
    loop {
        let m = match waiting.pop_front() {
            Some(m) => m,
            None => match read_message(&mut s)? {
                Some(m) => m,
                None => continue,
            },
        };
        if m.reply_to == Some(name_serial) {
            let owner = m.kind == 2 && In::new(&m.body, m.le).u32() == Some(1);
            crate::dbg_log(if owner { "dbus: serving org.freedesktop.Notifications" } else { "dbus: another program shows notifications; waiting for it to end" });
        }
        if m.kind == 4 && m.member == "NameAcquired" && In::new(&m.body, m.le).str() == Some(NAME) {
            crate::log_debug("dbus: the bus gave us org.freedesktop.Notifications");
        }
        if m.kind != 1 {
            continue;
        }
        // notify-send ends as soon as it is answered, so its parents are read first.
        let pids = if m.member == "Notify" {
            let mut b = Out::default();
            b.str(&m.sender);
            let (serial, q) = bus_call("GetConnectionUnixProcessID", "s", b);
            send(q)?;
            let pid = loop {
                match read_message(&mut s)? {
                    Some(r) if r.reply_to == Some(serial) => break (r.kind == 2).then(|| In::new(&r.body, r.le).u32()).flatten(),
                    Some(other) => waiting.push_back(other),
                    None => {}
                }
            };
            pid.map(crate::procinfo::lineage).unwrap_or_default()
        } else {
            Vec::new()
        };
        let (event, reply) = answer(&m, next_id, pids);
        if let Some(e) = event {
            match tx.try_send(e) {
                Ok(()) => crate::daemon::wake(),
                Err(mpsc::TrySendError::Full(_)) => crate::log_warn("dbus: too many unread notifications, one dropped"),
                Err(mpsc::TrySendError::Disconnected(_)) => return Ok(()),
            }
        }
        // Flag 1: the caller wants no reply.
        if m.flags & 1 == 0 {
            send(reply)?;
        }
    }
}

/// SASL EXTERNAL: the bus checks the uid we name against the socket's peer.
fn authenticate(s: &mut UnixStream) -> std::io::Result<()> {
    // SAFETY: getuid has no arguments and can not fail.
    let uid = unsafe { libc::getuid() }.to_string();
    let hex: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
    s.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes())?;
    let mut line = Vec::new();
    while !line.ends_with(b"\r\n") && line.len() < 1024 {
        let mut b = [0];
        s.read_exact(&mut b)?;
        line.push(b[0]);
    }
    if !line.starts_with(b"OK ") {
        return Err(std::io::Error::other(format!("the bus refused us: {}", String::from_utf8_lossy(&line).trim())));
    }
    s.write_all(b"BEGIN\r\n")
}

/// The event and the reply for one method call.
fn answer(m: &Msg, next_id: &mut u32, pids: Vec<u32>) -> (Option<Event>, Vec<u8>) {
    let reply = |sig: &str, b: Out| message(2, &[(6, 's', &m.sender), (8, 'g', sig)], Some(m.serial), b);
    let error = |name: &str, text: &str| {
        let mut b = Out::default();
        b.str(text);
        message(3, &[(4, 's', name), (6, 's', &m.sender), (8, 'g', "s")], Some(m.serial), b)
    };
    let mut b = Out::default();
    match m.member.as_str() {
        "Notify" => match parse_notify(&m.sig, &m.body, m.le) {
            Some((replaces, note, transient, wants_click)) => {
                let id = if replaces != 0 {
                    replaces
                } else {
                    let id = *next_id;
                    *next_id = next_id.checked_add(1).unwrap_or(1);
                    id
                };
                b.u32(id);
                // Text that is empty once cleaned is accepted and not shown.
                (note.clean().map(|note| Event::Notify { id, note, transient, wants_click, pids }), reply("u", b))
            }
            None => (None, error("org.freedesktop.DBus.Error.InvalidArgs", "Notify takes (susssasa{sv}i)")),
        },
        "CloseNotification" => match In::new(&m.body, m.le).u32().filter(|_| m.sig == "u") {
            Some(id) => (Some(Event::Close(id)), reply("", b)),
            None => (None, error("org.freedesktop.DBus.Error.InvalidArgs", "CloseNotification takes (u)")),
        },
        "GetCapabilities" => {
            // Browsers ask to hear about a click only where `actions` is
            // announced. Buttons besides the default one are not drawn.
            b.strs(&["body", "persistence", "actions"]);
            (None, reply("as", b))
        }
        "GetServerInformation" => {
            for s in ["tetron-wm", "tetronos", crate::VERSION, "1.2"] {
                b.str(s);
            }
            (None, reply("ssss", b))
        }
        "Introspect" => {
            b.str(INTROSPECT);
            (None, reply("s", b))
        }
        "Ping" => (None, reply("", b)),
        other => (None, error("org.freedesktop.DBus.Error.UnknownMethod", &format!("no method {other}"))),
    }
}

/// `Notify`'s arguments: the id to replace, the note, transient, wants a click.
fn parse_notify(sig: &str, body: &[u8], le: bool) -> Option<(u32, Note, bool, bool)> {
    if sig != "susssasa{sv}i" {
        return None;
    }
    let mut r = In::new(body, le);
    let app = r.str()?.to_string();
    let replaces = r.u32()?;
    r.str()?; // icon
    let title = r.str()?.to_string();
    let text = r.str()?.to_string();
    let end = r.array(4)?;
    let mut wants_click = false;
    while r.i < end {
        // Pairs of key and label; a label "default" must not count.
        wants_click |= r.str()? == "default";
        r.str()?;
    }
    let (mut urgency, mut transient) = (Urgency::Normal, false);
    let end = r.array(8)?;
    while r.i < end {
        r.align(8)?;
        let key = r.str()?.to_string();
        let t = r.sig()?.to_string();
        match (key.as_str(), t.as_str()) {
            ("urgency", "y") => {
                urgency = match r.u8()? {
                    0 => Urgency::Low,
                    2 => Urgency::Critical,
                    _ => Urgency::Normal,
                }
            }
            ("transient", "b") => transient = r.u32()? != 0,
            _ => r.skip(&mut t.as_bytes(), 0)?,
        }
    }
    let secs = match r.u32()? as i32 {
        ms if ms < 0 => None,
        ms => Some((ms as u32).div_ceil(1000)),
    };
    Some((replaces, Note { app, title, body: text, urgency, secs }, transient, wants_click))
}

const INTROSPECT: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node><interface name="org.freedesktop.Notifications">
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method>
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
<signal name="NotificationClosed"><arg type="u"/><arg type="u"/></signal>
<signal name="ActionInvoked"><arg type="u"/><arg type="s"/></signal>
</interface></node>"#;

// ── Wire format ──────────────────────────────────────────────────────────────

/// The parts of a message this service reads.
#[derive(Debug, Default)]
struct Msg {
    le: bool,
    /// 1 call, 2 reply, 3 error, 4 signal.
    kind: u8,
    flags: u8,
    serial: u32,
    reply_to: Option<u32>,
    member: String,
    sender: String,
    sig: String,
    body: Vec<u8>,
}

/// Values in D-Bus layout: each aligned to its size from the start.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn align(&mut self, n: usize) {
        self.0.resize(self.0.len().next_multiple_of(n), 0);
    }
    fn u32(&mut self, v: u32) {
        self.align(4);
        self.0.extend(v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend(s.as_bytes());
        self.0.push(0);
    }
    fn sig(&mut self, s: &str) {
        self.0.push(s.len() as u8);
        self.0.extend(s.as_bytes());
        self.0.push(0);
    }
    fn strs(&mut self, v: &[&str]) {
        let mut inner = Out::default();
        for s in v {
            inner.str(s);
        }
        self.u32(inner.0.len() as u32);
        self.0.extend(inner.0);
    }
}

/// A whole message. `fields` are header fields as (code, type, value).
fn message(kind: u8, fields: &[(u8, char, &str)], reply_to: Option<u32>, body: Out) -> Vec<u8> {
    message_with_serial(kind, fields, reply_to, body).1
}

fn message_with_serial(kind: u8, fields: &[(u8, char, &str)], reply_to: Option<u32>, body: Out) -> (u32, Vec<u8>) {
    // Zero is not a valid serial.
    let serial = SERIAL.fetch_add(1, Relaxed).max(1);
    let mut f = Out::default();
    for (code, t, v) in fields {
        if *t == 'g' && v.is_empty() {
            continue;
        }
        f.align(8);
        f.0.push(*code);
        f.sig(&t.to_string());
        if *t == 'g' { f.sig(v) } else { f.str(v) }
    }
    if let Some(r) = reply_to {
        f.align(8);
        f.0.push(5);
        f.sig("u");
        f.u32(r);
    }
    let mut m = Out(vec![b'l', kind, 0, 1]);
    m.u32(body.0.len() as u32);
    m.u32(serial);
    m.u32(f.0.len() as u32);
    m.0.extend(f.0); // starts at byte 16, so its own alignment holds
    m.align(8);
    m.0.extend(body.0);
    (serial, m.0)
}

/// A call to the bus itself, with its serial.
fn bus_call(member: &str, sig: &str, body: Out) -> (u32, Vec<u8>) {
    let f = [(1, 'o', "/org/freedesktop/DBus"), (2, 's', BUS), (3, 's', member), (6, 's', BUS), (8, 'g', sig)];
    message_with_serial(1, &f, None, body)
}

/// Read one message; `None` for one that is too large or malformed (skipped).
fn read_message(s: &mut impl Read) -> std::io::Result<Option<Msg>> {
    let mut h = [0u8; 16];
    s.read_exact(&mut h)?;
    let le = h[0] == b'l';
    let n = |i: usize| {
        let b = [h[i], h[i + 1], h[i + 2], h[i + 3]];
        if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }
    };
    let (body_len, fields_len) = (n(4) as usize, n(12) as usize);
    let pad = fields_len.next_multiple_of(8);
    if pad + body_len > MAX_MSG {
        std::io::copy(&mut s.take((pad + body_len) as u64), &mut std::io::sink())?;
        crate::log_warn(&format!("dbus: a message of {body_len} bytes was skipped"));
        return Ok(None);
    }
    let mut rest = vec![0; pad + body_len];
    s.read_exact(&mut rest)?;
    let body = rest.split_off(pad);
    rest.truncate(fields_len);
    let mut m = Msg { le, kind: h[1], flags: h[2], serial: n(8), body, ..Default::default() };
    Ok(read_fields(&rest, &mut m).map(|()| m))
}

fn read_fields(b: &[u8], m: &mut Msg) -> Option<()> {
    let mut r = In::new(b, m.le);
    while r.i < b.len() {
        r.align(8)?;
        let code = r.u8()?;
        let t = r.sig()?.to_string();
        match (code, t.as_str()) {
            (3, "s") => m.member = r.str()?.to_string(),
            (5, "u") => m.reply_to = Some(r.u32()?),
            (7, "s") => m.sender = r.str()?.to_string(),
            (8, "g") => m.sig = r.sig()?.to_string(),
            _ => r.skip(&mut t.as_bytes(), 0)?,
        }
    }
    Some(())
}

/// A reader that returns `None` instead of going past the end.
struct In<'a> {
    b: &'a [u8],
    i: usize,
    le: bool,
}

impl<'a> In<'a> {
    fn new(b: &'a [u8], le: bool) -> Self {
        In { b, i: 0, le }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn align(&mut self, n: usize) -> Option<()> {
        self.take(self.i.next_multiple_of(n) - self.i).map(|_| ())
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.align(4)?;
        let b = self.take(4)?.try_into().ok()?;
        Some(if self.le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }
    fn text(&mut self, n: usize) -> Option<&'a str> {
        let s = std::str::from_utf8(self.take(n)?).ok()?;
        self.take(1)?; // NUL
        Some(s)
    }
    fn str(&mut self) -> Option<&'a str> {
        let n = self.u32()? as usize;
        self.text(n)
    }
    fn sig(&mut self) -> Option<&'a str> {
        let n = self.u8()? as usize;
        self.text(n)
    }
    /// Enter an array of elements aligned to `elem`; returns where it ends.
    fn array(&mut self, elem: usize) -> Option<usize> {
        let n = self.u32()? as usize;
        self.align(elem)?;
        let end = self.i.checked_add(n)?;
        (end <= self.b.len()).then_some(end)
    }
    /// Skip one value of the first type in `t`, and take that type off `t`.
    fn skip(&mut self, t: &mut &[u8], depth: u8) -> Option<()> {
        if depth > 32 {
            return None;
        }
        let (&c, rest) = t.split_first()?;
        *t = rest;
        match c {
            b'y' => self.take(1).map(|_| ()),
            b'n' | b'q' => self.align(2).and_then(|()| self.take(2)).map(|_| ()),
            b'b' | b'i' | b'u' | b'h' => self.u32().map(|_| ()),
            b'x' | b't' | b'd' => self.align(8).and_then(|()| self.take(8)).map(|_| ()),
            b's' | b'o' => self.str().map(|_| ()),
            b'g' => self.sig().map(|_| ()),
            b'v' => {
                let s = self.sig()?;
                self.skip(&mut s.as_bytes(), depth + 1)
            }
            b'a' => {
                let elem = match t.first()? {
                    b'y' | b'g' | b'v' => 1,
                    b'n' | b'q' => 2,
                    b'x' | b't' | b'd' | b'(' | b'{' => 8,
                    _ => 4,
                };
                self.i = self.array(elem)?;
                skip_type(t, depth + 1)
            }
            b'(' => {
                self.align(8)?;
                while *t.first()? != b')' {
                    self.skip(t, depth + 1)?;
                }
                *t = &t[1..];
                Some(())
            }
            _ => None,
        }
    }
}

/// Take one complete type off `t`.
fn skip_type(t: &mut &[u8], depth: u8) -> Option<()> {
    if depth > 32 {
        return None;
    }
    let (&c, rest) = t.split_first()?;
    *t = rest;
    let close = match c {
        b'a' => return skip_type(t, depth + 1),
        b'(' => b')',
        b'{' => b'}',
        _ => return Some(()),
    };
    while *t.first()? != close {
        skip_type(t, depth + 1)?;
    }
    *t = &t[1..];
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Notify body with an image hint and a struct hint around the urgency.
    fn notify_body() -> Out {
        let mut b = Out::default();
        b.str("app");
        b.u32(0);
        b.str("icon");
        b.str("Title");
        b.str("Body");
        b.strs(&["default", "Open", "x", "default"]);
        b.u32(0); // hints length, patched below
        let at = b.0.len();
        b.align(8);
        let start = b.0.len();
        b.str("image-data");
        b.sig("(iiibiiay)");
        b.align(8);
        for v in [1, 1, 4, 1, 8, 4] {
            b.u32(v);
        }
        b.u32(3);
        b.0.extend([1, 2, 3]);
        b.align(8);
        b.str("odd");
        b.sig("a{sv}");
        b.u32(0);
        b.align(8);
        b.str("urgency");
        b.sig("y");
        b.0.push(2);
        let len = (b.0.len() - start) as u32;
        b.0[at - 4..at].copy_from_slice(&len.to_le_bytes());
        b.u32(2500);
        b
    }

    #[test]
    fn notify_arguments_survive_unknown_hints() {
        let (replaces, n, transient, click) = parse_notify("susssasa{sv}i", &notify_body().0, true).unwrap();
        assert_eq!((replaces, transient, click), (0, false, true));
        assert_eq!(n, Note { app: "app".into(), title: "Title".into(), body: "Body".into(), urgency: Urgency::Critical, secs: Some(3) });
    }

    #[test]
    fn truncated_input_is_refused_at_every_length() {
        let b = notify_body().0;
        for n in 0..b.len() {
            assert!(parse_notify("susssasa{sv}i", &b[..n], true).is_none(), "{n} bytes");
        }
        assert!(parse_notify("s", &b, true).is_none());
        // A signature nested without end must not recurse without end.
        let deep = "(".repeat(200);
        assert!(In::new(&[0; 64], true).skip(&mut deep.as_bytes(), 0).is_none());
        assert!(skip_type(&mut "a".repeat(200).as_bytes(), 0).is_none());
    }

    #[test]
    fn a_message_reads_back() {
        let mut b = Out::default();
        b.str("x");
        let (serial, m) = message_with_serial(1, &[(3, 's', "Notify"), (7, 's', ":1.5"), (8, 'g', "s")], Some(9), b);
        let r = read_message(&mut &m[..]).unwrap().unwrap();
        assert_eq!((r.kind, r.serial, r.reply_to), (1, serial, Some(9)));
        assert_eq!((r.member.as_str(), r.sender.as_str(), r.sig.as_str()), ("Notify", ":1.5", "s"));
        assert_eq!(In::new(&r.body, r.le).str(), Some("x"));
    }

    #[test]
    fn ids_count_up_and_a_replacement_keeps_its_own() {
        let mut next = 1;
        let call = || Msg { le: true, kind: 1, member: "Notify".into(), sig: "susssasa{sv}i".into(), body: notify_body().0, ..Default::default() };
        let id = |e: Option<Event>| match e { Some(Event::Notify { id, .. }) => id, e => panic!("{e:?}") };
        assert_eq!(id(answer(&call(), &mut next, vec![]).0), 1);
        assert_eq!(id(answer(&call(), &mut next, vec![]).0), 2);
        let mut m = call();
        m.body[8..12].copy_from_slice(&1u32.to_le_bytes()); // "app\0" ends at 8
        assert_eq!(id(answer(&m, &mut next, vec![]).0), 1);
        assert_eq!(next, 3);
    }

    #[test]
    fn browsers_are_told_that_a_click_is_reported() {
        let m = Msg { le: true, kind: 1, member: "GetCapabilities".into(), ..Default::default() };
        let reply = answer(&m, &mut 1, vec![]).1;
        assert!(reply.windows(8).any(|w| w == b"actions\0"));
    }

    #[test]
    fn bus_addresses() {
        assert_eq!(socket_of("unix:path=/run/user/1000/bus").unwrap().to_str(), Some("/run/user/1000/bus"));
        assert_eq!(socket_of("tcp:host=x;unix:guid=1,path=/tmp/a%20b").unwrap().to_str(), Some("/tmp/a b"));
        assert_eq!(socket_of("unix:abstract=/tmp/x"), None);
    }
}
