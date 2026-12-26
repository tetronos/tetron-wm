//! The view of a terminal that watches a shared desktop (WMSHARE-001, WMSHARE-003).
//!
//! The daemon draws one desktop in the size of the terminal that has control. A watching
//! terminal has another size, so its client keeps a copy of the whole desktop and shows a
//! part of it, with a bar in the last row. Moving that part needs no answer from the
//! daemon, so it is quick over a slow connection too.
//!
//! [`View::frame`] turns a frame of the daemon into a frame for this terminal, which then
//! takes the normal way to the screen (`client.rs`): every colour depth and the Kitty
//! pictures work without code of their own here. No socket and no terminal in this file.
//!
//! A terminal without Kitty graphics also uses it when it has control and somebody with
//! better graphics watches: no bar and no moving then, only the pictures as blocks.

use crate::buffer::CellBuffer;
use crate::cell::{Cell, Rgba};
use crate::compositor::CellChange;
use crate::geometry::{Point, Rect};
use crate::imgcells::{blocks, Blocks};
use crate::mouse::{MouseAction, MouseButton, MouseInput};
use crate::protocol::{ClientRole, FrameMsg, ImagePlacement, ShareInfo};
use crossterm::event::KeyCode;
use std::collections::HashMap;

/// What this terminal can draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shows {
    /// Kitty graphics.
    pub kitty: bool,
    /// Kitty pictures below the text (the wallpaper).
    pub layers: bool,
    /// A bare kernel console: no half blocks.
    pub vt: bool,
    /// Any colour at all.
    pub colour: bool,
}

/// What a key or the mouse asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewAct {
    Nothing,
    /// The view moved: draw it again.
    Redraw,
    Leave,
    /// Follow the pointer and the caret again.
    Follow,
    /// Take control back (WMSHARE-004).
    Take,
}

/// A picture this client has the bytes of.
struct Picture {
    /// Size in pixels.
    size: (u32, u32),
    /// The PNG, kept only when it is drawn as blocks here.
    png: Option<Vec<u8>>,
}

/// Which blocks: picture, part of it, size in cells.
type BlockKey = (u64, Option<[u32; 4]>, u16, u16);

pub struct View {
    shows: Shows,
    /// A bar and moving: false for the client in control.
    watching: bool,
    /// This client had control and may take it back.
    can_take: bool,
    /// Size of this terminal.
    term: (i32, i32),
    desk: CellBuffer,
    cursor: Option<Point>,
    images: Vec<ImagePlacement>,
    pictures: HashMap<u64, Picture>,
    /// Finished blocks, so that a still picture is converted once.
    blocks: HashMap<BlockKey, Option<Blocks>>,
    info: ShareInfo,
    /// The desktop cell at the top left of the view.
    origin: Point,
    follow: bool,
    /// Where a drag began, and the origin at that time.
    drag: Option<(Point, Point)>,
    /// What the terminal shows now. `None` until the daemon starts it with a full frame:
    /// after a change of size nothing on the screen can be trusted.
    shown: Option<CellBuffer>,
}

/// How near the pointer or the caret may come to the edge before the view follows.
const NEAR: (i32, i32) = (4, 2);
/// How far one arrow key moves the view.
const STEP: (i32, i32) = (8, 4);
const BAR_BG: Rgba = Rgba { r: 30, g: 60, b: 120, a: 255 };
const BAR_FG: Rgba = Rgba { r: 255, g: 255, b: 255, a: 255 };

impl View {
    /// `term`: size of this terminal. `watching`: see the field.
    pub fn new(shows: Shows, watching: bool, term: (i32, i32)) -> View {
        View {
            shows,
            watching,
            can_take: false,
            term,
            desk: CellBuffer::new(0, 0),
            cursor: None,
            images: Vec::new(),
            pictures: HashMap::new(),
            blocks: HashMap::new(),
            info: ShareInfo::default(),
            origin: Point::new(0, 0),
            follow: true,
            drag: None,
            shown: None,
        }
    }

    pub fn watching(&self) -> bool {
        self.watching
    }

    /// The terminal has another size. Nothing is drawn until the daemon, which is told as
    /// well, starts over with a full frame.
    pub fn resize(&mut self, w: i32, h: i32) {
        self.term = (w, h);
        self.shown = None;
        self.drag = None;
    }

    /// Take in a frame of the daemon and give the frame for this terminal.
    pub fn frame(&mut self, mut msg: FrameMsg) -> FrameMsg {
        self.can_take = msg.flags.role == Some(ClientRole::HostViewing);
        if let Some(info) = msg.share.take() {
            self.info = info;
        }
        if msg.clear {
            let size = (self.info.w, self.info.h);
            // The desktop has the size of the terminal in control.
            if !self.watching {
                self.term = size;
            }
            self.desk = CellBuffer::new(size.0, size.1);
            self.pictures.clear();
            self.blocks.clear();
            self.shown = Some(CellBuffer::new(self.term.0, self.term.1));
        }
        crate::protocol::unpack_spans(&msg.spans, &mut msg.changes);
        msg.spans.clear();
        for c in &msg.changes {
            self.desk.set(c.x, c.y, c.cell);
        }
        let blocky = self.shows.colour && !(self.shows.kitty && self.shows.layers);
        for b in &msg.image_data {
            use base64::Engine;
            let b64 = base64::engine::general_purpose::STANDARD;
            // The size stands in the first bytes; the rest is needed only for blocks.
            let head = b.png_base64.get(..64).unwrap_or(&b.png_base64);
            let size = b64.decode(head).ok().and_then(|h| crate::imagestore::png_size(&h));
            if let Some(size) = size {
                let png = if blocky { b64.decode(&b.png_base64).ok() } else { None };
                self.pictures.insert(b.id, Picture { size, png });
            }
        }
        if !self.shows.kitty {
            msg.image_data.clear();
        }
        self.images = std::mem::take(&mut msg.images);
        // The daemon forgets a picture that nothing shows and sends it again later.
        let images = &self.images;
        self.pictures.retain(|id, _| images.iter().any(|p| p.visible && p.id == *id));
        self.blocks.retain(|k, _| images.iter().any(|p| p.visible && block_key(p) == *k));

        let moved = std::mem::replace(&mut self.cursor, msg.cursor.take()) != self.cursor;
        self.follow_to(if moved { self.cursor } else { self.info.caret });
        self.clamp();
        let shown = self.shown.is_some();
        msg.changes = self.draw();
        // The terminal of a client that waits for its full frame is left alone.
        msg.images = if shown { self.placements() } else { Vec::new() };
        msg.frees_images &= shown;
        msg
    }

    /// The frame that shows the view after it moved.
    pub fn redraw(&mut self) -> FrameMsg {
        if self.shown.is_none() {
            return FrameMsg::default();
        }
        FrameMsg { changes: self.draw(), images: self.placements(), ..FrameMsg::default() }
    }

    /// Size of the part of the terminal that shows the desktop: without the bar.
    fn area(&self) -> (i32, i32) {
        (self.term.0, self.term.1 - self.watching as i32)
    }

    /// Whether the desktop is larger than the view.
    fn cut_off(&self) -> bool {
        let (w, h) = self.area();
        self.desk.width() > w || self.desk.height() > h
    }

    /// Keep the view on the desktop. A desktop smaller than the view sits at the top left.
    fn clamp(&mut self) {
        let (w, h) = self.area();
        self.origin.x = self.origin.x.min(self.desk.width() - w).max(0);
        self.origin.y = self.origin.y.min(self.desk.height() - h).max(0);
    }

    /// Bring `target` into the view when it is at the edge or outside. Centers on it in one
    /// jump: moving cell by cell would send the whole screen again for each cell.
    fn follow_to(&mut self, target: Option<Point>) {
        let (Some(p), true, true) = (target, self.follow, self.watching) else { return };
        let one = |at: i32, len: i32, near: i32, p: i32| {
            if p < at + near || p >= at + len - near { p - len / 2 } else { at }
        };
        let (w, h) = self.area();
        self.origin = Point::new(one(self.origin.x, w, NEAR.0, p.x), one(self.origin.y, h, NEAR.1, p.y));
    }

    /// Move the view; it no longer follows then.
    fn pan(&mut self, dx: i32, dy: i32) -> ViewAct {
        let old = self.origin;
        self.origin = Point::new(old.x.saturating_add(dx), old.y.saturating_add(dy));
        self.clamp();
        if self.origin == old {
            return ViewAct::Nothing;
        }
        self.follow = false;
        ViewAct::Redraw
    }

    /// A key while watching. Plain keys only.
    pub fn key(&mut self, code: KeyCode) -> ViewAct {
        let page = self.area().1.max(2) - 1;
        match code {
            KeyCode::Left => self.pan(-STEP.0, 0),
            KeyCode::Right => self.pan(STEP.0, 0),
            KeyCode::Up => self.pan(0, -STEP.1),
            KeyCode::Down => self.pan(0, STEP.1),
            KeyCode::PageUp => self.pan(0, -page),
            KeyCode::PageDown => self.pan(0, page),
            KeyCode::Home => self.pan(-self.origin.x, -self.origin.y),
            KeyCode::End => self.pan(self.desk.width(), self.desk.height()),
            KeyCode::Char('f') => self.act(ViewAct::Follow),
            KeyCode::Char('q') => ViewAct::Leave,
            KeyCode::Char('t') if self.can_take => ViewAct::Take,
            _ => ViewAct::Nothing,
        }
    }

    /// The mouse while watching: the wheel and a drag move the view, the bar has buttons.
    pub fn mouse(&mut self, ev: MouseInput) -> ViewAct {
        let p = Point::new(ev.col, ev.row);
        match (ev.button, ev.action) {
            (MouseButton::Left, MouseAction::Down) => {
                if let Some(&(_, _, act)) = self.bar().1.iter().find(|(r, ..)| r.contains(p)) {
                    return self.act(act);
                }
                self.drag = Some((p, self.origin));
                ViewAct::Nothing
            }
            (_, MouseAction::Up) => {
                self.drag = None;
                ViewAct::Nothing
            }
            // Some consoles report a drag as a plain move.
            (_, MouseAction::Drag | MouseAction::Move) => match self.drag {
                // The desktop moves with the pointer, like paper under a hand.
                Some((from, origin)) => {
                    self.pan(origin.x - (p.x - from.x) - self.origin.x, origin.y - (p.y - from.y) - self.origin.y)
                }
                None => ViewAct::Nothing,
            },
            (_, MouseAction::ScrollUp) if ev.mods.shift => self.pan(-STEP.0, 0),
            (_, MouseAction::ScrollDown) if ev.mods.shift => self.pan(STEP.0, 0),
            (_, MouseAction::ScrollUp) => self.pan(0, -3),
            (_, MouseAction::ScrollDown) => self.pan(0, 3),
            _ => ViewAct::Nothing,
        }
    }

    fn act(&mut self, act: ViewAct) -> ViewAct {
        if act != ViewAct::Follow {
            return act;
        }
        self.follow = true;
        self.follow_to(self.info.caret.or(self.cursor));
        self.clamp();
        ViewAct::Redraw
    }

    /// The bar: its texts, and its buttons as rectangle, label and action. Drawing and
    /// clicks both use this, so they can not differ.
    fn bar(&self) -> (Vec<String>, Vec<(Rect, String, ViewAct)>) {
        if !self.watching || self.term.1 < 1 {
            return (Vec::new(), Vec::new());
        }
        let (w, y) = (self.term.0, self.term.1 - 1);
        let mut labels = vec![(" q LEAVE ", ViewAct::Leave)];
        if self.can_take {
            labels.push((" t TAKE CONTROL ", ViewAct::Take));
        }
        if !self.follow && self.cut_off() {
            labels.push((" f FOLLOW ", ViewAct::Follow));
        }
        let mut x = w;
        let mut buttons = Vec::new();
        for (label, act) in labels {
            let len = label.len() as i32;
            if x < len {
                break;
            }
            x -= len;
            buttons.push((Rect::new(x, y, len, 1), label.to_string(), act));
            x -= 1;
        }
        let mut texts = vec![match (self.info.host_away, &self.info.controller) {
            (Some(s), _) if self.can_take => format!("HOST AWAY, YOU HAVE CONTROL IN {s} s"),
            (Some(s), _) => format!("HOST AWAY, {s} s LEFT"),
            (None, Some(who)) => format!("{} HAS CONTROL", who.to_uppercase()),
            (None, None) => "VIEW ONLY".to_string(),
        }];
        if self.info.guests > 1 {
            texts.push(format!("{} WATCHING", self.info.guests));
        }
        if self.cut_off() {
            texts.push("move: arrows, wheel or drag".to_string());
        }
        // Whatever does not fit goes, the last text first.
        while !texts.is_empty() && texts.iter().map(|t| t.chars().count() as i32 + 3).sum::<i32>() > x {
            texts.pop();
        }
        (texts, buttons)
    }

    /// The whole desktop with the pictures this terminal can not draw as blocks.
    fn with_blocks(&mut self) -> std::borrow::Cow<'_, CellBuffer> {
        let shows = self.shows;
        let as_blocks = |p: &&ImagePlacement| {
            p.visible && shows.colour && !p.cells && if p.z.is_some() { !shows.layers } else { !shows.kitty }
        };
        if !self.images.iter().any(|p| as_blocks(&p)) {
            return std::borrow::Cow::Borrowed(&self.desk);
        }
        let mut desk = self.desk.clone();
        for p in self.images.iter().filter(as_blocks) {
            let pictures = &self.pictures;
            let made = self.blocks.entry(block_key(p)).or_insert_with(|| {
                let png = pictures.get(&p.id)?.png.as_ref()?;
                blocks(png, p.src, p.cols as i32, p.rows as i32)
            });
            if let Some(b) = made {
                b.draw(&mut desk, Point::new(p.rect.x, p.rect.y), p.z.is_some(), shows.vt);
            }
        }
        // A picture above the text would hide the mouse pointer.
        if let Some(p) = self.cursor {
            if let Some(&c) = self.desk.get(p.x, p.y) {
                desk.set(p.x, p.y, c);
            }
        }
        std::borrow::Cow::Owned(desk)
    }

    /// Draw the view and give the cells that differ from what the terminal shows.
    fn draw(&mut self) -> Vec<CellChange> {
        let Some(shown) = self.shown.take() else { return Vec::new() };
        let (w, h) = self.area();
        let origin = self.origin;
        let bar = self.bar();
        let mut out = CellBuffer::new(self.term.0, self.term.1);
        {
            let desk = self.with_blocks();
            for y in 0..h.min(desk.height() - origin.y) {
                for x in 0..w.min(desk.width() - origin.x) {
                    let Some(&(mut c)) = desk.get(origin.x + x, origin.y + y) else { continue };
                    // A wide character that the edge cuts in half can not be drawn.
                    let first_half_missing = c.ch == '\0' && x == 0;
                    let second_half_missing = x == w - 1 && desk.get(origin.x + x + 1, origin.y + y).is_some_and(|n| n.ch == '\0');
                    if first_half_missing || second_half_missing {
                        c.ch = ' ';
                    }
                    out.set(x, y, c);
                }
            }
        }
        if self.watching && self.term.1 > 0 {
            let y = self.term.1 - 1;
            for x in 0..self.term.0 {
                out.set(x, y, Cell { ch: ' ', fg: BAR_FG, bg: BAR_BG, attrs: Default::default() });
            }
            out.write_str(1, y, &bar.0.join(" \u{b7} "), BAR_FG, BAR_BG);
            for (r, label, _) in &bar.1 {
                out.write_str(r.x, y, label, BAR_BG, BAR_FG);
            }
        }
        let mut changes = Vec::new();
        for y in 0..out.height() {
            for (x, (new, old)) in out.row(y).iter().zip(shown.row(y)).enumerate() {
                if new != old {
                    changes.push(CellChange { x: x as i32, y, cell: *new });
                }
            }
        }
        self.shown = Some(out);
        changes
    }

    /// The Kitty pictures, moved and cut to the view. One that is outside keeps its data in
    /// the terminal, since the daemon sends that only once: it stays in the list at a place
    /// that is never drawn.
    fn placements(&self) -> Vec<ImagePlacement> {
        let (w, h) = self.area();
        let view = Rect::new(self.origin.x, self.origin.y, w, h);
        let drawn = self.images.iter().filter(|p| self.shows.kitty && (p.z.is_none() || self.shows.layers));
        drawn.map(|p| self.cut(p, view).unwrap_or(ImagePlacement { rect: Rect::new(-1, -1, p.rect.w, p.rect.h), ..p.clone() })).collect()
    }

    /// The part of `p` inside `view`, in the coordinates of the terminal.
    fn cut(&self, p: &ImagePlacement, view: Rect) -> Option<ImagePlacement> {
        let full = Rect::new(p.rect.x, p.rect.y, p.cols as i32, p.rows as i32);
        let part = full.intersect(view)?;
        if part.w <= 0 || part.h <= 0 {
            return None;
        }
        let rect = Rect::new(part.x - view.x, part.y - view.y, part.w, part.h);
        if part == full {
            return Some(ImagePlacement { rect, ..p.clone() });
        }
        // Which pixels belong to the cells that are left.
        let (iw, ih) = self.pictures.get(&p.id)?.size;
        let [sx, sy, sw, sh] = p.src.unwrap_or([0, 0, iw, ih]);
        let px = |cells: i32, all: i32, len: u32| (cells as u64 * len as u64 / all as u64) as u32;
        let (x0, x1) = (px(part.x - full.x, full.w, sw), px(part.x - full.x + part.w, full.w, sw));
        let (y0, y1) = (px(part.y - full.y, full.h, sh), px(part.y - full.y + part.h, full.h, sh));
        let src = [sx + x0, sy + y0, (x1 - x0).max(1), (y1 - y0).max(1)];
        Some(ImagePlacement { rect, cols: part.w as u16, rows: part.h as u16, src: Some(src), ..p.clone() })
    }
}

fn block_key(p: &ImagePlacement) -> BlockKey {
    (p.id, p.src, p.cols, p.rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imgcells::tests::png;
    use crate::mouse::MouseMods;
    use crate::protocol::ImageBlob;

    const KITTY: Shows = Shows { kitty: true, layers: true, vt: false, colour: true };
    const PLAIN: Shows = Shows { kitty: false, layers: false, vt: false, colour: true };

    /// A desktop of `w` x `h` where each cell names its column and row.
    fn letter(x: i32, y: i32) -> char {
        char::from(b'a' + ((x + y * 7) % 26) as u8)
    }

    fn full(w: i32, h: i32) -> FrameMsg {
        let cells = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        FrameMsg {
            changes: cells.map(|(x, y)| CellChange { x, y, cell: Cell { ch: letter(x, y), bg: Rgba::TERM_BG, ..Cell::default() } }).collect(),
            clear: true,
            frees_images: true,
            share: Some(ShareInfo { w, h, guests: 1, ..Default::default() }),
            ..Default::default()
        }
    }

    /// Frames applied to a terminal, as the client does it.
    struct Term(CellBuffer);
    impl Term {
        fn apply(&mut self, m: &FrameMsg) {
            if m.clear {
                self.0 = CellBuffer::new(self.0.width(), self.0.height());
            }
            for c in &m.changes {
                self.0.set(c.x, c.y, c.cell);
            }
        }
        fn row(&self, y: i32) -> String {
            self.0.row(y).iter().map(|c| c.ch).collect()
        }
    }

    fn setup(shows: Shows, term: (i32, i32), msg: FrameMsg) -> (View, Term, FrameMsg) {
        let mut v = View::new(shows, true, term);
        let mut t = Term(CellBuffer::new(term.0, term.1));
        let m = v.frame(msg);
        t.apply(&m);
        (v, t, m)
    }

    fn assert_shows(v: &View, t: &Term) {
        let (w, h) = v.area();
        for y in 0..h {
            for x in 0..w {
                assert_eq!(t.0.get(x, y).unwrap().ch, letter(v.origin.x + x, v.origin.y + y), "cell {x},{y} at {:?}", v.origin);
            }
        }
    }

    #[test]
    fn the_view_moves_over_the_desktop_and_stops_at_its_edges() {
        let (mut v, mut t, _) = setup(KITTY, (40, 11), full(100, 50));
        assert_shows(&v, &t);
        for (key, origin) in [
            (KeyCode::Right, (8, 0)),
            (KeyCode::Down, (8, 4)),
            (KeyCode::End, (60, 40)),
            (KeyCode::Left, (52, 40)),
            (KeyCode::Up, (52, 36)),
            (KeyCode::PageUp, (52, 27)),
            (KeyCode::Home, (0, 0)),
        ] {
            assert_eq!(v.key(key), ViewAct::Redraw, "{key:?}");
            assert_eq!((v.origin.x, v.origin.y), origin, "{key:?}");
            t.apply(&v.redraw());
            assert_shows(&v, &t);
        }
        assert_eq!(v.key(KeyCode::Up), ViewAct::Nothing, "already at the edge");
        assert_eq!(v.key(KeyCode::Char('x')), ViewAct::Nothing);
        assert_eq!(v.key(KeyCode::Char('q')), ViewAct::Leave);
    }

    /// WMSHARE-004: only a client that had control has the key and the button for it.
    #[test]
    fn a_client_that_had_control_can_take_it_back() {
        let (mut v, t, _) = setup(KITTY, (70, 11), full(100, 50));
        assert_eq!(v.key(KeyCode::Char('t')), ViewAct::Nothing, "a guest");
        assert!(!t.row(10).contains("TAKE"));
        let had_control = |away| {
            let mut msg = full(100, 50);
            msg.flags.role = Some(ClientRole::HostViewing);
            let share = msg.share.as_mut().unwrap();
            (share.controller, share.host_away) = (Some("Anna".into()), away);
            msg
        };
        let (mut v, mut t, _) = setup(KITTY, (70, 11), had_control(None));
        assert!(t.row(10).contains("ANNA HAS CONTROL"), "{}", t.row(10));
        assert_eq!(v.key(KeyCode::Char('t')), ViewAct::Take);
        let x = t.row(10).find("t TAKE CONTROL").expect("the button") as i32;
        let click = MouseInput { col: x, row: 10, button: MouseButton::Left, action: MouseAction::Down, mods: MouseMods::default() };
        assert_eq!(v.mouse(click), ViewAct::Take);
        t.apply(&v.frame(had_control(Some(9))));
        assert!(t.row(10).contains("YOU HAVE CONTROL IN 9 s"), "{}", t.row(10));
    }

    #[test]
    fn a_change_outside_the_view_sends_nothing_and_shows_after_moving() {
        let (mut v, mut t, _) = setup(KITTY, (40, 11), full(100, 50));
        let cell = Cell { ch: '#', ..Cell::default() };
        let m = v.frame(FrameMsg { changes: vec![CellChange { x: 90, y: 45, cell }], ..Default::default() });
        assert!(m.changes.is_empty());
        v.key(KeyCode::End);
        t.apply(&v.redraw());
        assert_eq!(t.0.get(30, 5).unwrap().ch, '#');
    }

    #[test]
    fn the_view_follows_the_pointer_and_the_caret_until_it_is_moved_by_hand() {
        let (mut v, _, _) = setup(KITTY, (40, 11), full(100, 50));
        let at = |x, y| FrameMsg { cursor: Some(Point::new(x, y)), ..Default::default() };
        v.frame(at(20, 5));
        assert_eq!(v.origin, Point::new(0, 0), "well inside");
        v.frame(at(37, 5));
        assert_eq!(v.origin, Point::new(17, 0), "near the right edge");
        v.frame(at(99, 49));
        assert_eq!(v.origin, Point::new(60, 40));
        // Typing: the pointer rests and the caret moves.
        let caret = ShareInfo { w: 100, h: 50, caret: Some(Point::new(3, 3)), ..Default::default() };
        v.frame(FrameMsg { share: Some(caret), ..at(99, 49) });
        assert_eq!(v.origin, Point::new(0, 0));
        v.key(KeyCode::Right);
        v.frame(at(99, 49));
        v.frame(at(98, 49));
        assert_eq!(v.origin, Point::new(8, 0), "moved by hand: stays");
        assert_eq!(v.key(KeyCode::Char('f')), ViewAct::Redraw);
        assert_eq!(v.origin, Point::new(0, 0), "follows again");
    }

    fn mouse(button: MouseButton, action: MouseAction, col: i32, row: i32) -> MouseInput {
        MouseInput { col, row, button, action, mods: MouseMods::default() }
    }

    #[test]
    fn the_mouse_drags_scrolls_and_presses_the_buttons() {
        let (mut v, t, _) = setup(KITTY, (60, 11), full(100, 50));
        v.mouse(mouse(MouseButton::Left, MouseAction::Down, 30, 8));
        assert_eq!(v.mouse(mouse(MouseButton::Left, MouseAction::Drag, 20, 3)), ViewAct::Redraw);
        assert_eq!(v.origin, Point::new(10, 5));
        v.mouse(mouse(MouseButton::Left, MouseAction::Up, 20, 3));
        assert_eq!(v.mouse(mouse(MouseButton::None, MouseAction::Move, 1, 1)), ViewAct::Nothing);
        v.mouse(mouse(MouseButton::None, MouseAction::ScrollDown, 1, 1));
        assert_eq!(v.origin, Point::new(10, 8));
        assert!(t.row(10).contains("VIEW ONLY"), "{}", t.row(10));
        // Both buttons, where they are drawn.
        let m = v.redraw();
        let mut t = t;
        t.apply(&m);
        let row = t.row(10);
        let col = |s: &str| row.chars().collect::<String>().split(s).next().unwrap().chars().count() as i32;
        assert_eq!(v.mouse(mouse(MouseButton::Left, MouseAction::Down, col("FOLLOW"), 10)), ViewAct::Redraw);
        assert!(v.follow);
        assert_eq!(v.mouse(mouse(MouseButton::Left, MouseAction::Down, col("LEAVE"), 10)), ViewAct::Leave);
    }

    #[test]
    fn a_wide_character_cut_by_an_edge_is_a_space() {
        let mut msg = full(20, 3);
        for (x, ch) in [(7, '\u{1F4C1}'), (8, '\0'), (9, '\u{1F4C1}'), (10, '\0')] {
            msg.changes.push(CellChange { x, y: 0, cell: Cell { ch, ..Cell::default() } });
        }
        let (mut v, t, _) = setup(KITTY, (10, 4), msg);
        assert_eq!(t.0.get(7, 0).unwrap().ch, '\u{1F4C1}');
        assert_eq!(t.0.get(9, 0).unwrap().ch, ' ', "its right half is outside");
        v.key(KeyCode::Right);
        let mut t = t;
        t.apply(&v.redraw());
        assert_eq!(v.origin.x, 8);
        assert_eq!(t.0.get(0, 0).unwrap().ch, ' ', "its left half is outside");
        assert_eq!(t.0.get(1, 0).unwrap().ch, '\u{1F4C1}');
    }

    #[test]
    fn a_small_desktop_sits_at_the_top_left_and_a_tiny_terminal_does_not_panic() {
        let (mut v, t, _) = setup(KITTY, (30, 10), full(12, 4));
        assert_eq!(v.key(KeyCode::End), ViewAct::Nothing);
        assert_eq!(t.0.get(11, 3).unwrap().ch, letter(11, 3));
        assert_eq!(t.0.get(12, 3).unwrap(), &Cell::default());
        for size in [(0, 0), (1, 1), (3, 1), (5, 2)] {
            let (mut v, _, _) = setup(PLAIN, size, full(12, 4));
            for k in [KeyCode::End, KeyCode::PageUp, KeyCode::Char('f')] {
                v.key(k);
                v.redraw();
            }
        }
    }

    #[test]
    fn after_a_resize_nothing_is_drawn_until_the_full_frame() {
        let (mut v, _, _) = setup(KITTY, (40, 11), full(100, 50));
        v.resize(50, 20);
        v.key(KeyCode::Right);
        assert!(v.redraw().changes.is_empty());
        assert!(v.frame(FrameMsg { cursor: Some(Point::new(1, 1)), ..Default::default() }).changes.is_empty());
        let mut t = Term(CellBuffer::new(50, 20));
        t.apply(&v.frame(full(100, 50)));
        assert_shows(&v, &t);
    }

    fn picture(id: u64, r: Rect, z: Option<i32>) -> (ImagePlacement, ImageBlob) {
        let bytes = png(80, 40, |_, y| if y < 20 { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
        let place = ImagePlacement { id, rect: r, cols: r.w as u16, rows: r.h as u16, visible: true, src: None, z, cells: false };
        (place, ImageBlob { id, png_base64: crate::kitty::b64(&bytes) })
    }

    #[test]
    fn a_picture_is_cut_at_each_edge_and_kept_when_outside() {
        // 8x4 cells of 10x10 pixels each.
        let (place, blob) = picture(5, Rect::new(30, 8, 8, 4), None);
        let msg = FrameMsg { images: vec![place], image_data: vec![blob], ..full(100, 50) };
        let (mut v, _, m) = setup(KITTY, (34, 11), msg);
        assert_eq!(m.image_data.len(), 1);
        let p = &m.images[0];
        assert_eq!((p.rect, p.cols, p.rows, p.src), (Rect::new(30, 8, 4, 2), 4, 2, Some([0, 0, 40, 20])), "right and lower edge");
        v.origin = Point::new(33, 9);
        let p = &v.redraw().images[0];
        assert_eq!((p.rect, p.src), (Rect::new(0, 0, 5, 3), Some([30, 10, 50, 30])), "left and upper edge");
        v.origin = Point::new(10, 5);
        let p = &v.redraw().images[0];
        assert_eq!((p.rect, p.src), (Rect::new(20, 3, 8, 4), None), "all of it");
        v.origin = Point::new(66, 40);
        let p = &v.redraw().images[0];
        assert!(p.visible && p.rect.x < 0, "not drawn, and not freed either");
    }

    #[test]
    fn a_terminal_without_graphics_gets_blocks_and_keeps_icon_glyphs() {
        let (place, blob) = picture(5, Rect::new(2, 1, 4, 1), None);
        let (icon, icon_blob) = picture(6, Rect::new(10, 1, 4, 1), None);
        let (wall, wall_blob) = picture(7, Rect::new(0, 0, 30, 8), Some(crate::kitty::Z_BELOW_BG));
        let images = vec![place, ImagePlacement { cells: true, ..icon }, wall];
        let msg = || {
            let (_, a) = picture(5, Rect::new(0, 0, 1, 1), None);
            let _ = &a;
            FrameMsg { images: images.clone(), image_data: vec![blob.clone(), icon_blob.clone(), wall_blob.clone()], ..full(30, 8) }
        };
        let (_, t, m) = setup(PLAIN, (30, 9), msg());
        assert!(m.images.is_empty() && m.image_data.is_empty(), "no graphics to a terminal without them");
        assert_eq!(t.0.get(3, 1).unwrap().ch, '▀');
        assert_eq!(t.0.get(10, 1).unwrap().ch, letter(10, 1), "the icon keeps its glyph");
        let label = t.0.get(20, 0).unwrap();
        assert_eq!((label.ch, label.bg), (letter(20, 0), Rgba::rgb(255, 0, 0)), "text on the wallpaper");
        // Kitty graphics without the layer below the text: only the wallpaper is blocks.
        let (_, t, m) = setup(Shows { layers: false, ..KITTY }, (30, 9), msg());
        assert_eq!(m.images.iter().map(|p| p.id).collect::<Vec<_>>(), [5, 6]);
        assert_eq!(t.0.get(20, 0).unwrap().bg, Rgba::rgb(255, 0, 0));
        // Black and white: text only.
        let (_, t, _) = setup(Shows { colour: false, ..PLAIN }, (30, 9), msg());
        assert_eq!(t.0.get(3, 1).unwrap().ch, letter(3, 1));
    }

    #[test]
    fn the_client_in_control_gets_blocks_but_no_bar() {
        let (place, blob) = picture(5, Rect::new(2, 1, 4, 1), None);
        let mut v = View::new(PLAIN, false, (30, 8));
        let mut t = Term(CellBuffer::new(30, 8));
        t.apply(&v.frame(FrameMsg { images: vec![place], image_data: vec![blob], cursor: Some(Point::new(3, 1)), ..full(30, 8) }));
        assert_eq!(t.0.get(4, 1).unwrap().ch, '▀');
        assert_eq!(t.0.get(3, 1).unwrap().ch, letter(3, 1), "the pointer stays visible");
        assert_eq!(t.0.get(0, 7).unwrap().ch, letter(0, 7), "the last row belongs to the desktop");
    }

    #[test]
    fn the_bar_says_what_matters_and_fits_any_width() {
        let mut msg = full(100, 50);
        msg.share = Some(ShareInfo { w: 100, h: 50, guests: 3, host_away: Some(42), ..Default::default() });
        let (_, t, _) = setup(KITTY, (100, 5), msg);
        let row = t.row(4);
        assert!(row.contains("HOST AWAY, 42 s LEFT") && row.contains("3 WATCHING") && row.contains("q LEAVE"), "{row}");
        let (_, t, _) = setup(KITTY, (24, 5), full(100, 50));
        assert!(t.row(4).contains("VIEW ONLY") && t.row(4).contains("q LEAVE") && !t.row(4).contains("move"), "{}", t.row(4));
    }
}
