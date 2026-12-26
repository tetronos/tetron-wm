//! Desktop notifications: the message type, the scanner that finds them in an
//! app's output (OSC 9, OSC 777, OSC 99) and the cards at the top right.
//!
//! Every source ends in `SessionCore::post_note`: hosted apps (here), other
//! programs over D-Bus (`crate::dbus`) and `tetron-wm notify`. The text comes
//! from programs we do not control, so [`Note::clean`] runs on all of it.

use crate::buffer::CellBuffer;
use crate::cell::{Cell, Rgba};
use crate::compositor::Layer;
use crate::geometry::{Point, Rect};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Urgency {
    Low,
    #[default]
    Normal,
    /// Its card stays until it is clicked.
    Critical,
}

/// One message, as any source sends it.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// The sending program, empty when it is the window's own title.
    #[serde(default)]
    pub app: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub urgency: Urgency,
    /// Seconds the card shows; 0 until clicked, `None` the `notify_secs` setting.
    #[serde(default)]
    pub secs: Option<u32>,
}

/// Without the text: it may be private, and whole messages are logged with `{:?}`.
impl std::fmt::Debug for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Note({:?}, {} + {} bytes, {:?}, {:?})", self.app, self.title.len(), self.body.len(), self.urgency, self.secs)
    }
}

const MAX_TITLE: usize = 200;
const MAX_BODY: usize = 1000;

/// `s` without control characters and the invisible ones that reorder text, at
/// most `max` characters. Line breaks survive only with `lines`.
pub(crate) fn clean(s: &str, max: usize, lines: bool) -> String {
    let t: String = s
        .chars()
        .filter(|c| !matches!(*c as u32, 0x200b..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069 | 0xfeff | 0x0d))
        .map(|c| if c.is_control() && !(lines && c == '\n') { ' ' } else { c })
        .take(max)
        .collect();
    t.trim().to_string()
}

impl Note {
    /// The note with safe, bounded text; `None` when nothing is left to show.
    pub fn clean(self) -> Option<Note> {
        let app = clean(&self.app, 40, false);
        let mut title = clean(&self.title, MAX_TITLE, false);
        let mut body = clean(&self.body, MAX_BODY, true);
        if title.is_empty() {
            title = clean(&std::mem::take(&mut body), MAX_TITLE, false);
        }
        (!title.is_empty()).then_some(Note { app, title, body, ..self })
    }
}

// ── OSC scanner ──────────────────────────────────────────────────────────────

/// Longest OSC kept; a longer one (a clipboard store) is skipped to its end.
const MAX_OSC: usize = 8192;
/// Undrained notes kept per app, so a loop printing them can not grow memory.
pub const MAX_PENDING: usize = 16;

#[derive(Default, PartialEq)]
enum St {
    #[default]
    Text,
    Esc,
    Osc,
    OscEsc,
}

/// Watches an app's output for notification sequences. It only reads: the
/// emulator gets the same bytes and ignores these. State persists across reads.
#[derive(Default)]
pub struct OscTap {
    st: St,
    buf: Vec<u8>,
    /// An OSC 99 message arriving in parts (`d=0`): its id and text so far.
    partial: Option<(String, Note)>,
}

impl OscTap {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Note> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            match self.st {
                St::Text => match memchr::memchr(0x1b, &bytes[i..]) {
                    Some(n) => {
                        i += n;
                        self.st = St::Esc;
                    }
                    None => break,
                },
                St::Esc => {
                    self.st = match b {
                        b']' => {
                            self.buf.clear();
                            St::Osc
                        }
                        0x1b => St::Esc,
                        _ => St::Text,
                    }
                }
                St::Osc => match b {
                    0x07 => self.end(&mut out),
                    0x1b => self.st = St::OscEsc,
                    // CAN and SUB abort a sequence.
                    0x18 | 0x1a => self.st = St::Text,
                    _ => {
                        if self.buf.len() <= MAX_OSC {
                            self.buf.push(b);
                        }
                    }
                },
                St::OscEsc => match b {
                    b'\\' => self.end(&mut out),
                    // Any other escape ends the OSC; this one may start another.
                    b']' => {
                        self.buf.clear();
                        self.st = St::Osc;
                    }
                    0x1b => {}
                    _ => self.st = St::Text,
                },
            }
            i += 1;
        }
        out
    }

    fn end(&mut self, out: &mut Vec<Note>) {
        self.st = St::Text;
        if self.buf.len() > MAX_OSC {
            return;
        }
        let text = String::from_utf8_lossy(&self.buf).into_owned();
        let note = match text.split_once(';') {
            Some(("9", rest)) => osc9(rest),
            Some(("777", rest)) => osc777(rest),
            Some(("99", rest)) => self.osc99(rest),
            _ => None,
        };
        out.extend(note.and_then(Note::clean));
    }

    /// Kitty's protocol: `metadata;payload`, metadata `key=value` joined by `:`.
    /// Title and body may come in parts under one id; `d=0` says more follows.
    fn osc99(&mut self, rest: &str) -> Option<Note> {
        let (meta, payload) = rest.split_once(';')?;
        let get = |k: &str| meta.split(':').find_map(|kv| kv.split_once('=').filter(|(n, _)| *n == k).map(|(_, v)| v));
        let text = if get("e") == Some("1") {
            use base64::Engine;
            // Padding is optional in the protocol.
            let raw = base64::engine::general_purpose::STANDARD_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
            String::from_utf8_lossy(&raw).into_owned()
        } else {
            payload.to_string()
        };
        let id = get("i").unwrap_or("").to_string();
        let mut note = match self.partial.take() {
            Some((have, n)) if have == id => n,
            _ => Note::default(),
        };
        match get("p").unwrap_or("title") {
            "title" => note.title.push_str(&text),
            "body" => note.body.push_str(&text),
            // Icons, buttons, close and support queries carry no text to show.
            "icon" | "buttons" => {}
            _ => return None,
        }
        match get("u") {
            Some("0") => note.urgency = Urgency::Low,
            Some("2") => note.urgency = Urgency::Critical,
            _ => {}
        }
        if get("d") == Some("0") {
            if note.title.len() + note.body.len() <= MAX_OSC {
                self.partial = Some((id, note));
            }
            return None;
        }
        Some(note)
    }
}

/// `9;message` (iTerm2). ConEmu uses the same number for commands whose first
/// field is a number, `9;4;...` being the progress bar many tools print.
fn osc9(rest: &str) -> Option<Note> {
    let first = rest.split(';').next().unwrap_or("");
    if !first.is_empty() && first.len() <= 2 && first.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(Note { title: rest.to_string(), ..Default::default() })
}

/// `777;notify;title;body` (urxvt, also Ghostty and WezTerm).
fn osc777(rest: &str) -> Option<Note> {
    let rest = rest.strip_prefix("notify;")?;
    let (title, body) = rest.split_once(';').unwrap_or((rest, ""));
    Some(Note { title: title.into(), body: body.into(), ..Default::default() })
}

// ── Cards ────────────────────────────────────────────────────────────────────

/// Cards drawn at once; older ones wait below and move up as these go.
const MAX_SHOWN: usize = 3;
/// Cards kept at all. Every note is in the tray list too.
const MAX_CARDS: usize = 20;
const CARD_W: i32 = 44;
const MAX_BODY_LINES: usize = 4;

struct Card {
    key: u64,
    note: Note,
    /// How long it shows, counted from when it is first drawn; `None`: until clicked.
    life: Option<Duration>,
    since: Option<Instant>,
}

/// What a click on the cards means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardClick {
    /// The card itself: go to its sender.
    Open(u64),
    /// Its `x`.
    Dismiss(u64),
}

/// The cards at the top right, newest first.
#[derive(Default)]
pub struct Cards(Vec<Card>);

impl Cards {
    /// Show `note` on top, or in place of the card with the same `key`.
    pub fn push(&mut self, key: u64, note: Note, default_secs: u32) {
        let secs = match (note.secs, note.urgency) {
            (Some(s), _) => s,
            (None, Urgency::Critical) => 0,
            (None, _) => default_secs,
        };
        let card = Card { key, note, life: (secs > 0).then(|| Duration::from_secs(secs.into())), since: None };
        match self.0.iter_mut().find(|c| c.key == key) {
            Some(c) => *c = card,
            None => self.0.insert(0, card),
        }
        self.0.truncate(MAX_CARDS);
    }

    pub fn remove(&mut self, key: u64) {
        self.0.retain(|c| c.key != key);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Start the clock of the cards now on screen and drop the ones whose time
    /// is up, returning their keys. A card waiting below the others, or posted
    /// while no client is attached, does not age.
    pub fn tick(&mut self, now: Instant, w: i32, h: i32) -> Vec<u64> {
        let shown = self.rects(w, h).len();
        for c in self.0.iter_mut().take(shown) {
            c.since.get_or_insert(now);
        }
        let over = |c: &Card| matches!((c.since, c.life), (Some(s), Some(l)) if now.duration_since(s) >= l);
        let gone = self.0.iter().filter(|c| over(c)).map(|c| c.key).collect();
        self.0.retain(|c| !over(c));
        gone
    }

    /// The rect of each card on screen, shared by drawing and clicks.
    fn rects(&self, w: i32, h: i32) -> Vec<Rect> {
        let cw = CARD_W.min(w - 2);
        let mut out = Vec::new();
        if cw < 12 {
            return out;
        }
        let mut y = 1; // below the menubar
        for c in self.0.iter().take(MAX_SHOWN) {
            let ch = 3 + body_lines(&c.note.body, (cw - 4) as usize).len() as i32;
            if y + ch > h {
                break;
            }
            out.push(Rect::new(w - cw - 1, y, cw, ch));
            y += ch;
        }
        out
    }

    /// The click at `p`, or `None` when no card is there.
    pub fn click(&self, p: Point, w: i32, h: i32) -> Option<CardClick> {
        let (i, r) = self.rects(w, h).into_iter().enumerate().find(|(_, r)| r.contains(p))?;
        let key = self.0[i].key;
        // The x and the cells around it, so a near miss does not open the card.
        let on_x = p.y <= r.y + 1 && p.x >= r.x + r.w - 4;
        Some(if on_x { CardClick::Dismiss(key) } else { CardClick::Open(key) })
    }

    pub fn render(&self, w: i32, h: i32) -> Vec<Layer> {
        let t = crate::theme::current();
        self.rects(w, h)
            .into_iter()
            .zip(&self.0)
            .map(|(r, c)| {
                let edge = match c.note.urgency {
                    Urgency::Critical => t.error,
                    Urgency::Normal => t.accent,
                    Urgency::Low => t.border,
                };
                let mut buf = CellBuffer::new(r.w, r.h);
                frame(&mut buf, r.w, r.h, edge, t.text, t.window_bg);
                let inner = (r.w - 4) as usize;
                let head = heading(&c.note);
                buf.write_str(2, 1, &fit(&head, inner - 2), edge, t.window_bg);
                buf.write_str(r.w - 3, 1, "x", t.dim, t.window_bg);
                for (i, l) in body_lines(&c.note.body, inner).iter().enumerate() {
                    buf.write_str(2, 2 + i as i32, l, t.text, t.window_bg);
                }
                Layer { z: 4900, origin: Point::new(r.x, r.y), buf, opacity: 1.0, scissor: None }
            })
            .collect()
    }
}

/// `App: title`, or the title alone when it already names the app.
pub fn heading(n: &Note) -> String {
    // notify-send names itself unless told otherwise, which says nothing.
    if n.app.is_empty() || n.app == "notify-send" || n.title.to_lowercase().starts_with(&n.app.to_lowercase()) {
        n.title.clone()
    } else {
        format!("{}: {}", n.app, n.title)
    }
}

fn frame(buf: &mut CellBuffer, w: i32, h: i32, edge: Rgba, fg: Rgba, bg: Rgba) {
    buf.fill(Cell { ch: ' ', fg, bg, attrs: Default::default() });
    let bar: String = "─".repeat((w - 2).max(0) as usize);
    buf.write_str(0, 0, &format!("╭{bar}╮"), edge, bg);
    buf.write_str(0, h - 1, &format!("╰{bar}╯"), edge, bg);
    for y in 1..h - 1 {
        buf.write_str(0, y, "│", edge, bg);
        buf.write_str(w - 1, y, "│", edge, bg);
    }
}

/// One entry per cell: a wide character is followed by a blank, as in a
/// terminal grid, and zero-width ones are left out.
fn cells(s: &str) -> Vec<char> {
    use unicode_width::UnicodeWidthChar;
    let mut v = Vec::new();
    for c in s.chars() {
        match c.width().unwrap_or(0) {
            0 => {}
            1 => v.push(c),
            _ => v.extend([c, ' ']),
        }
    }
    v
}

/// `s` in at most `w` cells, with `…` when cut.
pub fn fit(s: &str, w: usize) -> String {
    let mut v = cells(s);
    if v.len() > w {
        v.truncate(w.saturating_sub(1));
        v.push('…');
    }
    v.into_iter().collect()
}

/// The body wrapped at spaces to `w` cells, at most [`MAX_BODY_LINES`] lines.
fn body_lines(body: &str, w: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for para in body.lines().filter(|l| !l.trim().is_empty()) {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let have = cells(&line).len();
            if have > 0 && have + 1 + cells(word).len() > w {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    if out.len() > MAX_BODY_LINES {
        out.truncate(MAX_BODY_LINES);
        out[MAX_BODY_LINES - 1].push_str(" …");
        // Keep the mark visible when the line was full.
        let last = &out[MAX_BODY_LINES - 1];
        if cells(last).len() > w {
            out[MAX_BODY_LINES - 1] = format!("{}…", cells(last).into_iter().take(w - 1).collect::<String>());
        }
    }
    out.iter().map(|l| fit(l, w)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(s: &str) -> Option<Note> {
        let mut v = OscTap::default().feed(s.as_bytes());
        assert!(v.len() <= 1);
        v.pop()
    }

    #[test]
    fn osc_9_and_777_with_either_terminator() {
        assert_eq!(one("a\x1b]9;Build done\x07b").unwrap().title, "Build done");
        let n = one("\x1b]777;notify;CI;all green; really\x1b\\").unwrap();
        assert_eq!((n.title.as_str(), n.body.as_str()), ("CI", "all green; really"));
        assert_eq!(one("\x1b]777;precmd\x07"), None);
    }

    #[test]
    fn progress_and_other_oscs_are_not_messages() {
        for s in ["\x1b]9;4;1;50\x07", "\x1b]9;4;0\x1b\\", "\x1b]0;title\x07", "\x1b]52;c;QUJD\x07", "\x1b]9;\x07"] {
            assert_eq!(one(s), None, "{s:?}");
        }
        assert_eq!(one("\x1b]9;42 tests passed\x07").unwrap().title, "42 tests passed");
    }

    #[test]
    fn a_sequence_split_at_every_byte_is_found_once() {
        let s = b"x\x1b[1m\x1b]9;hi there\x1b\\y";
        for at in 0..s.len() {
            let mut t = OscTap::default();
            let mut v = t.feed(&s[..at]);
            v.extend(t.feed(&s[at..]));
            assert_eq!(v.len(), 1, "split at {at}");
            assert_eq!(v[0].title, "hi there");
        }
    }

    #[test]
    fn an_oversized_osc_is_skipped_and_the_next_is_found() {
        let s = format!("\x1b]9;{}\x07\x1b]9;ok\x07", "a".repeat(MAX_OSC * 2));
        let v = OscTap::default().feed(s.as_bytes());
        assert_eq!(v.iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["ok"]);
    }

    #[test]
    fn osc_99_parts_base64_and_urgency() {
        assert_eq!(one("\x1b]99;;Hello\x1b\\").unwrap().title, "Hello");
        let n = one("\x1b]99;i=1:d=0;Title\x1b\\\x1b]99;i=1:p=body:u=2:e=1;Ym9keQ\x1b\\").unwrap();
        assert_eq!((n.title.as_str(), n.body.as_str(), n.urgency), ("Title", "body", Urgency::Critical));
        assert_eq!(one("\x1b]99;i=1:p=?;\x1b\\"), None, "a support query");
        assert_eq!(one("\x1b]99;i=1:p=close;\x1b\\"), None);
    }

    #[test]
    fn text_is_cleaned_and_bounded() {
        let n = Note { title: "a\x1b[31mb\u{202e}c\nd".into(), body: "one\ntwo\x07".into(), ..Default::default() }.clean().unwrap();
        assert_eq!(n.title, "a [31mbc d");
        assert_eq!(n.body, "one\ntwo");
        let n = Note { title: " ".into(), body: "only body".into(), ..Default::default() }.clean().unwrap();
        assert_eq!((n.title.as_str(), n.body.as_str()), ("only body", ""));
        assert!(Note::default().clean().is_none());
        let long = Note { title: "x".repeat(5000), body: "y".repeat(5000), ..Default::default() }.clean().unwrap();
        assert_eq!((long.title.len(), long.body.len()), (MAX_TITLE, MAX_BODY));
    }

    fn note(t: &str) -> Note {
        Note { title: t.into(), ..Default::default() }
    }

    #[test]
    fn cards_expire_once_shown_and_critical_ones_stay() {
        let mut c = Cards::default();
        let t0 = Instant::now();
        c.push(1, note("a"), 5);
        c.push(2, Note { urgency: Urgency::Critical, ..note("b") }, 5);
        assert!(c.tick(t0, 100, 30).is_empty());
        assert!(c.tick(t0 + Duration::from_secs(4), 100, 30).is_empty());
        assert_eq!(c.tick(t0 + Duration::from_secs(5), 100, 30), [1]);
        assert!(c.tick(t0 + Duration::from_secs(500), 100, 30).is_empty());
        // A waiting card ages only from when there is room for it.
        let mut c = Cards::default();
        for k in 1..=4 {
            c.push(k, note("n"), 5);
        }
        c.tick(t0, 100, 30);
        assert_eq!(c.tick(t0 + Duration::from_secs(5), 100, 30), [4, 3, 2]);
        assert!(c.tick(t0 + Duration::from_secs(6), 100, 30).is_empty());
        assert_eq!(c.tick(t0 + Duration::from_secs(11), 100, 30), [1]);
    }

    #[test]
    fn clicks_hit_what_is_drawn() {
        let mut c = Cards::default();
        c.push(1, Note { body: "some text ".repeat(30), ..note("old") }, 5);
        c.push(2, note("new"), 5);
        let layers = c.render(100, 30);
        assert_eq!(layers.len(), 2);
        for (l, key) in layers.iter().zip([2, 1]) {
            let (o, w, h) = (l.origin, l.buf.width(), l.buf.height());
            assert!(o.x >= 0 && o.x + w <= 100 && o.y >= 1 && o.y + h <= 30);
            assert_eq!(l.buf.get(w - 3, 1).unwrap().ch, 'x');
            assert_eq!(c.click(Point::new(o.x + w - 3, o.y + 1), 100, 30), Some(CardClick::Dismiss(key)));
            assert_eq!(c.click(Point::new(o.x + 3, o.y + 1), 100, 30), Some(CardClick::Open(key)));
        }
        assert_eq!(c.click(Point::new(5, 5), 100, 30), None);
        assert!(c.render(10, 30).is_empty() && c.render(100, 3).is_empty(), "no room, no card");
    }

    #[test]
    fn the_heading_names_the_app_once_and_debug_hides_the_text() {
        let n = |app: &str| Note { app: app.into(), title: "Disk full".into(), ..Default::default() };
        assert_eq!(heading(&n("Mail")), "Mail: Disk full");
        assert_eq!(heading(&n("notify-send")), "Disk full");
        assert_eq!(heading(&n("disk")), "Disk full");
        assert!(!format!("{:?}", n("Mail")).contains("Disk"));
    }

    #[test]
    fn wrapping_respects_cells() {
        assert_eq!(body_lines("aaa bbb ccc", 7), ["aaa bbb", "ccc"]);
        assert_eq!(body_lines("abcdefghij", 5), ["abcd…"]);
        let many = body_lines(&"word ".repeat(40), 9);
        assert_eq!(many.len(), MAX_BODY_LINES);
        assert!(many[3].ends_with('…') && many.iter().all(|l| cells(l).len() <= 9), "{many:?}");
        assert_eq!(cells("日x"), ['日', ' ', 'x']);
    }
}
