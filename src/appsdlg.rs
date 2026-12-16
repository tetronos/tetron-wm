//! Settings > App Collections dialog (WMINST-011): a box per collection of
//! the catalog, ticked when chosen; ticking one ticks the collections it
//! advises, which the user may untick. Apply opens a confirmation of what
//! is installed and removed, with focus on Cancel. The dialog only decides;
//! the session runs tetron-appstore in a terminal window.

use crate::buffer::CellBuffer;
use crate::cell::Rgba;
use crate::collections::{App, Coll, RemovePlan};

fn pal_bg() -> Rgba { crate::theme::current().window_bg }
fn pal_fg() -> Rgba { crate::theme::current().text }
fn pal_dim() -> Rgba { crate::theme::current().dim }
fn pal_sel() -> Rgba { crate::theme::current().active_bg }
fn pal_accent() -> Rgba { crate::theme::current().accent }

/// The download size line of the confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Download {
    /// The manager can not estimate a size: none shown.
    NotApt,
    Computing,
    Known(u64),
    Unknown,
}

/// The live-session sentence of an install confirmation: the RAM-backed
/// room left and, when the need is known, whether the change fits.
fn live_note(free: u64, need: Option<u64>) -> String {
    let mb = |b: u64| b / 1_000_000;
    match need {
        Some(n) if n > free => format!(
            " NOT ENOUGH ROOM: this live session keeps changes in RAM; about {} MB free, this needs about {} MB. Install TetronOS to a disk first, or use more RAM.",
            mb(free),
            mb(n)
        ),
        Some(n) => format!(" Live session: changes are kept in RAM; about {} MB free, this needs about {} MB.", mb(free), mb(n)),
        None => format!(" Live session: changes are kept in RAM; about {} MB free, which a collection can exceed.", mb(free)),
    }
}

/// What a key or click asks of Settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    Close,
    /// Apply was chosen: Settings asks tetron-appstore what removing
    /// [`AppsDlg::to_remove`] takes, then calls [`AppsDlg::confirm_with`].
    Plan,
    /// Install these collections, then remove those; `bool`: with the apps
    /// with their own installers.
    Apply { install: Vec<String>, remove: Vec<String>, scripts: bool },
    /// Compute the download size of [`AppsDlg::download_pkgs`] off the loop.
    Download,
}

#[derive(Debug)]
struct Confirm {
    install: Vec<String>,
    remove: Vec<String>,
    /// The apps to install (once each, the box applied).
    adding: Vec<App>,
    /// The lines the confirmation lists.
    lines: Vec<String>,
    scroll: usize,
    /// Focus on the OK button; Cancel otherwise.
    ok: bool,
    download: Download,
    /// How much the installed system grows (apt), when known.
    grow: Option<u64>,
    /// The last line of the list has been on screen (set by render): OK stays off until then,
    /// so nothing is installed or removed that was never shown.
    end_seen: std::cell::Cell<bool>,
}

#[derive(Debug)]
pub struct AppsDlg {
    /// Free bytes on `/` in a live session (changes kept in RAM), else None.
    live_free: Option<u64>,
    sized: bool,
    colls: Vec<Coll>,
    ticked: Vec<bool>,
    sel: usize,
    scripts: bool,
    /// A short answer under the list ("Nothing to change.").
    note: Option<String>,
    confirm: Option<Confirm>,
    /// How many list lines the last render showed (0: not rendered yet), for paging and the end check.
    view_rows: std::cell::Cell<usize>,
}

/// `s` in lines of at most `width` characters, broken between words (a
/// word longer than a line is split).
fn wrap(s: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        while word.len() > width {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(word.drain(..width).collect());
        }
        let n = cur.chars().count();
        if n > 0 && n + 1 + word.len() > width {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.extend(word);
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

/// `s` cut to `width` characters, ending in an ellipsis when something was cut.
fn fit(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        return s.to_string();
    }
    let mut t: String = s.chars().take(width.saturating_sub(1)).collect();
    t.push('\u{2026}');
    t
}

/// "recommended" as "Recommended"; tetron-wm-tools keeps its lower-case
/// name: "tetron-wm tools".
fn title(name: &str) -> String {
    if let Some(rest) = name.strip_prefix("tetron-wm-") {
        return format!("tetron-wm {rest}");
    }
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl AppsDlg {
    /// `colls`: tetron-appstore's `collection list` here; `sized`: the manager can estimate the download (apt, a Nix dry build).
    pub fn new(colls: Vec<Coll>, sized: bool) -> AppsDlg {
        let ticked = colls.iter().map(|c| c.chosen).collect();
        AppsDlg { live_free: None, sized, colls, ticked, sel: 0, scripts: true, note: None, confirm: None, view_rows: std::cell::Cell::new(0) }
    }

    fn rows(&self) -> usize {
        self.colls.len() + 2
    }

    fn checkbox_row(&self) -> usize {
        self.colls.len()
    }

    #[cfg(test)]
    fn apply_row(&self) -> usize {
        self.colls.len() + 1
    }

    /// The missing apps of `c` that installing it adds, with the box applied.
    fn adds<'a>(&self, c: &'a Coll) -> impl Iterator<Item = &'a App> {
        let scripts = self.scripts;
        c.missing.iter().filter(move |a| scripts || !a.is_script())
    }

    /// Tick or untick collection `i`; ticking also ticks what it advises.
    fn flip(&mut self, i: usize) {
        self.note = None;
        let on = !self.ticked[i];
        self.ticked[i] = on;
        if on {
            for a in self.colls[i].advises.clone() {
                if let Some(j) = self.colls.iter().position(|c| c.name == a) {
                    self.ticked[j] = true;
                }
            }
        }
    }

    /// The ticked collections that are new or have apps to add.
    pub fn to_install(&self) -> Vec<String> {
        self.colls
            .iter()
            .zip(&self.ticked)
            .filter(|(c, &t)| t && (!c.chosen || self.adds(c).next().is_some()))
            .map(|(c, _)| c.name.clone())
            .collect()
    }

    /// The chosen collections that were unticked.
    pub fn to_remove(&self) -> Vec<String> {
        self.colls.iter().zip(&self.ticked).filter(|(c, &t)| c.chosen && !t).map(|(c, _)| c.name.clone()).collect()
    }

    /// The apps installing [`Self::to_install`] adds, each once.
    fn adding(&self) -> Vec<App> {
        let names = self.to_install();
        let mut seen = std::collections::BTreeSet::new();
        self.colls
            .iter()
            .filter(|c| names.contains(&c.name))
            .flat_map(|c| self.adds(c))
            .filter(|a| seen.insert(a.id.clone()))
            .cloned()
            .collect()
    }

    /// Open the confirmation with what removing takes (None: tetron-appstore
    /// did not say; the collections are named instead). Returns Download when
    /// the download size is to be computed.
    pub fn confirm_with(&mut self, plan: Option<RemovePlan>) -> Outcome {
        let (install, remove) = (self.to_install(), self.to_remove());
        let adding = self.adding();
        let mut lines = Vec::new();
        if !adding.is_empty() {
            lines.push(format!("Install ({}):", install.join(", ")));
            lines.extend(adding.iter().map(|a| match a.kind.as_str() {
                "script" => format!("  {} (its own installer)", a.id),
                "release" => format!("  {} (release download)", a.id),
                _ => format!("  {}", a.id),
            }));
        } else if !install.is_empty() {
            lines.push(format!("Choose ({}): every app is here already", install.join(", ")));
        }
        if !remove.is_empty() {
            lines.push(format!("Remove ({}):", remove.join(", ")));
            match &plan {
                Some(p) if p.apps.is_empty() && p.debs.is_empty() => lines.push("  nothing tetron-appstore installed for them".into()),
                Some(p) => lines.extend(p.debs.iter().chain(&p.apps).map(|n| format!("  {n}"))),
                None => lines.push("  what tetron-appstore installed for them (it did not say what)".into()),
            }
        }
        let fetch = self.sized && adding.iter().any(|a| !a.package.is_empty() && !a.is_script());
        let download = match (self.sized, fetch) {
            (false, _) => Download::NotApt,
            (true, true) => Download::Computing,
            (true, false) => Download::Known(0),
        };
        let grow = (self.sized && !fetch).then_some(0);
        self.confirm = Some(Confirm { install, remove, adding, lines, scroll: 0, ok: false, download, grow, end_seen: std::cell::Cell::new(false) });
        if fetch { Outcome::Download } else { Outcome::None }
    }

    /// The packages whose download size the confirmation shows.
    pub fn download_pkgs(&self) -> Vec<String> {
        self.confirm
            .as_ref()
            .map(|c| c.adding.iter().filter(|a| a.kind == "package" && !a.package.is_empty()).map(|a| a.package.clone()).collect())
            .unwrap_or_default()
    }

    pub fn set_download(&mut self, est: Option<crate::packaging::InstallEstimate>) {
        if let Some(c) = self.confirm.as_mut() {
            c.download = est.map_or(Download::Unknown, |e| Download::Known(e.download));
            c.grow = est.map(|e| e.grow);
        }
    }

    /// Free bytes on `/` in a live session (changes kept in RAM), else None.
    pub fn set_live_free(&mut self, free: Option<u64>) {
        self.live_free = free;
    }

    /// What the change needs on disk: apt's download and growth plus a share
    /// per app with its own installer or a release; None while apt has not said.
    fn need_bytes(c: &Confirm) -> Option<u64> {
        let own = c.adding.iter().filter(|a| a.kind != "package").count() as u64;
        let apt = match (c.download, c.grow) {
            (Download::Known(d), Some(g)) => d + g,
            (Download::NotApt, _) => 0,
            _ => return None,
        };
        Some(apt + own * crate::packaging::SCRIPT_APP_BYTES)
    }

    pub fn up(&mut self) {
        self.scroll_by(-1);
    }

    pub fn down(&mut self) {
        self.scroll_by(1);
    }

    /// The highest first line of the confirmation list: the last page ends at the last line.
    fn max_scroll(&self, c: &Confirm) -> usize {
        let n = c.lines.len();
        match self.view_rows.get() {
            0 => n.saturating_sub(1),
            rows => n.saturating_sub(rows),
        }
    }

    /// Move the confirmation list (or the choice) by `d` lines, positive = down.
    fn scroll_by(&mut self, d: i32) {
        let max = self.confirm.as_ref().map(|c| self.max_scroll(c));
        match (self.confirm.as_mut(), max) {
            (Some(c), Some(max)) => c.scroll = (c.scroll as i64 + d as i64).clamp(0, max as i64) as usize,
            _ => self.sel = (self.sel as i64 + d as i64).clamp(0, self.rows() as i64 - 1) as usize,
        }
    }

    /// PageDown / PageUp: one page of the confirmation list (less one line, to keep the context).
    pub fn page(&mut self, down: bool) {
        if self.confirm.is_none() {
            return;
        }
        let page = self.view_rows.get().saturating_sub(1).max(1) as i32;
        self.scroll_by(if down { page } else { -page });
    }

    /// The mouse wheel, positive = wheel up: three lines a notch in the confirmation list.
    pub fn wheel(&mut self, lines: i32) {
        let per = if self.confirm.is_some() { 3 } else { 1 };
        self.scroll_by(-lines * per);
    }

    /// Left / Right: switch the confirmation's button; flip a box.
    pub fn side(&mut self) {
        if let Some(c) = self.confirm.as_mut() {
            c.ok = !c.ok;
        } else if self.sel < self.colls.len() {
            self.flip(self.sel);
        } else if self.sel == self.checkbox_row() {
            self.scripts = !self.scripts;
        }
    }

    /// Esc: back from the confirmation, else close.
    pub fn esc(&mut self) -> Outcome {
        if self.confirm.take().is_some() { Outcome::None } else { Outcome::Close }
    }

    /// Enter (and Space on the choice list).
    pub fn enter(&mut self) -> Outcome {
        // Nothing is installed or removed that was never shown: until the last line of the list has
        // been on screen, Enter on OK pages down instead.
        if let Some(c) = self.confirm.as_ref() {
            if c.ok && self.view_rows.get() > 0 && !c.end_seen.get() {
                self.page(true);
                return Outcome::None;
            }
        }
        if let Some(c) = self.confirm.take() {
            if !c.ok {
                return Outcome::None;
            }
            return Outcome::Apply { install: c.install, remove: c.remove, scripts: self.scripts };
        }
        match self.sel {
            i if i < self.colls.len() => self.flip(i),
            i if i == self.checkbox_row() => self.scripts = !self.scripts,
            _ if self.to_install().is_empty() && self.to_remove().is_empty() => self.note = Some("Nothing to change.".into()),
            _ => return Outcome::Plan,
        }
        Outcome::None
    }

    /// A click at content row `y` (0 = the section title line) and column
    /// `x` relative to the content's left edge, for content height `h`.
    pub fn click(&mut self, x: i32, y: i32, h: i32) -> Outcome {
        if self.confirm.is_some() {
            if y == h - 2 {
                if let Some(c) = self.confirm.as_mut() {
                    c.ok = x < 14;
                }
                return self.enter();
            }
            return Outcome::None;
        }
        let row = y - 5;
        if row >= 0 && (row as usize) < self.rows() {
            self.sel = row as usize;
            return self.enter();
        }
        Outcome::None
    }

    /// The state column of collection `i`.
    fn state_of(&self, i: usize) -> String {
        let c = &self.colls[i];
        let n = self.adds(c).count();
        match (c.chosen, self.ticked[i]) {
            (true, false) => "remove".into(),
            (true, true) if n == 0 => "all installed".into(),
            (true, true) => format!("{n} missing"),
            (false, true) => format!("{n} to add"),
            (false, false) => format!("{} apps", c.apps),
        }
    }

    /// Draw into the content area starting at column `cx`; `w`, `h` are the
    /// whole panel's size.
    pub fn render(&self, buf: &mut CellBuffer, cx: i32, w: i32, h: i32) {
        let width = (w - cx - 1).max(10) as usize;
        let put = |buf: &mut CellBuffer, y: i32, s: &str, fg: Rgba, bg: Rgba| {
            let s: String = s.chars().take(width).collect();
            buf.write_str(cx, y, &s, fg, bg);
        };
        put(buf, 1, "App Collections", pal_accent(), pal_bg());
        let Some(c) = self.confirm.as_ref() else {
            let chosen: Vec<String> = self.colls.iter().filter(|c| c.chosen).map(|c| c.name.clone()).collect();
            let missing: usize = self.colls.iter().filter(|c| c.chosen).map(|c| c.missing.len()).sum();
            let have = match missing {
                0 => crate::collections::names_text(&chosen),
                n => format!("{}, {n} missing", crate::collections::names_text(&chosen)),
            };
            put(buf, 3, &format!("Chosen: {have}"), pal_fg(), pal_bg());
            for i in 0..self.rows() {
                let y = 5 + i as i32;
                let sel = i == self.sel;
                let line = if i < self.colls.len() {
                    let tick = if self.ticked[i] { "[x]" } else { "[ ]" };
                    format!("{tick} {:<15} {}", title(&self.colls[i].name), self.state_of(i))
                } else if i == self.checkbox_row() {
                    let tick = if self.scripts { "[x]" } else { "[ ]" };
                    format!("{tick} also the apps with their own installers")
                } else {
                    "[ Apply ]".to_string()
                };
                let (fg, bg) = if sel { (pal_fg(), pal_sel()) } else { (pal_dim(), pal_bg()) };
                put(buf, y, &fit(&format!("{} {line}", if sel { "\u{25B8}" } else { " " }), width), fg, bg);
            }
            // The selected collection's description and the advised ones not ticked lead the help.
            let mut help = String::new();
            if let Some(n) = &self.note {
                help.push_str(n);
                help.push(' ');
            }
            if let Some(c) = self.colls.get(self.sel) {
                help.push_str(&format!("{}: {}", title(&c.name), c.description.trim_end_matches('.')));
                let off: Vec<&str> = c
                    .advises
                    .iter()
                    .filter(|a| self.colls.iter().zip(&self.ticked).any(|(o, &t)| &o.name == *a && !t))
                    .map(String::as_str)
                    .collect();
                if !off.is_empty() {
                    help.push_str(&format!("; advises {}, not ticked", off.join(" and ")));
                }
                help.push_str(". ");
            }
            help.push_str(
                "Space or Enter ticks; ticking a collection ticks the ones it advises, untick them if you like. \
Apply shows what changes first, then runs it in a terminal window, where sudo asks for your password. Esc closes.",
            );
            for (i, l) in wrap(&help, width).iter().enumerate() {
                put(buf, 6 + self.rows() as i32 + i as i32, l, pal_dim(), pal_bg());
            }
            return;
        };
        let n = c.adding.len();
        let dl = match c.download {
            Download::NotApt | Download::Known(0) => String::new(),
            Download::Computing => ", download size: computing\u{2026}".into(),
            Download::Known(b) => format!(", download {}", crate::packaging::fmt_download(b)),
            Download::Unknown => ", download size unknown".into(),
        };
        let mut parts = Vec::new();
        if !c.install.is_empty() {
            parts.push(format!("{n} {} to add{dl}", if n == 1 { "app" } else { "apps" }));
        }
        if !c.remove.is_empty() {
            parts.push(format!("remove {}", c.remove.join(", ")));
        }
        let mut y = 3;
        for l in wrap(&format!("Apply: {}", parts.join("; ")), width) {
            put(buf, y, &l, pal_fg(), pal_bg());
            y += 1;
        }
        let mut info = String::from("Needs your sudo password");
        if !c.install.is_empty() {
            info.push_str(" and the network. Apps already here are kept");
        }
        info.push('.');
        if !c.remove.is_empty() {
            info.push_str(" Remove takes only what tetron-appstore installed for these collections and no other chosen one lists; a package another one needs stays.");
        }
        if let Some(free) = self.live_free.filter(|_| !c.install.is_empty()) {
            info.push_str(&live_note(free, Self::need_bytes(c)));
        }
        // The list comes first: the explanation shrinks to one line when the window is short, so
        // that at least a handful of the lines are on screen.
        let mut info_lines = wrap(&info, width);
        if (h - 3 - (y + info_lines.len() as i32 + 1)) < 6 {
            info_lines.truncate(1);
        }
        for l in &info_lines {
            put(buf, y, l, pal_dim(), pal_bg());
            y += 1;
        }
        let top = y + 1;
        // The list ends above the position line and the buttons.
        let rows = (h - 3 - top).max(1) as usize;
        self.view_rows.set(rows);
        for (i, l) in c.lines.iter().skip(c.scroll).take(rows).enumerate() {
            put(buf, top + i as i32, &fit(&format!("  {l}"), width), pal_fg(), pal_bg());
        }
        if c.scroll + rows >= c.lines.len() {
            c.end_seen.set(true);
        }
        if c.lines.len() > rows {
            let last = (c.scroll + rows).min(c.lines.len());
            put(buf, h - 3, &format!("  {}-{} of {}   Up/Down, PgUp/PgDn, wheel", c.scroll + 1, last, c.lines.len()), pal_dim(), pal_bg());
        }
        let ok = if c.install.is_empty() { "[ Remove ]" } else { "[ Install ]" };
        let gated = !c.end_seen.get();
        let (of, ob) = if c.ok && !gated { (pal_fg(), pal_sel()) } else { (pal_dim(), pal_bg()) };
        let (cf, cb) = if c.ok { (pal_dim(), pal_bg()) } else { (pal_fg(), pal_sel()) };
        buf.write_str(cx, h - 2, ok, of, ob);
        buf.write_str(cx + 14, h - 2, "[ Cancel ]", cf, cb);
        let hint = if gated { "Scroll to the end of the list first (Down, PgDn, wheel)" } else { "Left/Right switch, Enter, Esc back" };
        buf.write_str(cx + 26, h - 2, &fit(hint, width.saturating_sub(26)), if gated { pal_accent() } else { pal_dim() }, pal_bg());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, kind: &str) -> App {
        App { id: id.into(), kind: kind.into(), package: if kind == "package" { id.into() } else { String::new() } }
    }

    fn coll(name: &str, advises: &[&str], chosen: bool, missing: Vec<App>) -> Coll {
        Coll { name: name.into(), description: format!("The {name} apps."), advises: advises.iter().map(|s| s.to_string()).collect(), chosen, apps: 10, missing }
    }

    /// desktop and essentials chosen (essentials lacks tmux and opencode),
    /// recommended (lazygit, tmux) and extras not.
    fn dlg(apt: bool) -> AppsDlg {
        AppsDlg::new(
            vec![
                coll("tetron-wm-tools", &[], true, vec![]),
                coll("essentials", &["tetron-wm-tools"], true, vec![app("tmux", "package"), app("opencode", "script")]),
                coll("recommended", &["essentials", "tetron-wm-tools"], false, vec![app("lazygit", "package"), app("tmux", "package"), app("glow", "release")]),
                coll("extras", &["recommended", "essentials", "tetron-wm-tools"], false, vec![app("git", "package")]),
            ],
            apt,
        )
    }

    fn text(d: &AppsDlg, w: i32, h: i32) -> String {
        let mut b = CellBuffer::new(w, h);
        d.render(&mut b, 16, w, h);
        (0..h).map(|y| (0..w).filter_map(|x| b.get(x, y).map(|c| c.ch)).collect::<String>()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn ticking_a_collection_ticks_what_it_advises_and_they_can_be_unticked() {
        let mut d = dlg(false);
        d.ticked = vec![false; 4];
        d.sel = 2;
        d.enter();
        assert_eq!(d.ticked, [true, true, true, false], "recommended ticks essentials and desktop");
        d.sel = 0;
        d.enter();
        assert_eq!(d.ticked, [false, true, true, false], "desktop unticked again");
        d.sel = 2;
        d.side();
        d.side();
        assert_eq!(d.ticked, [true, true, true, false], "ticking again ticks the advised again");
    }

    #[test]
    fn apply_installs_the_new_and_the_incomplete_and_removes_the_unticked() {
        let mut d = dlg(false);
        assert_eq!(d.to_install(), ["essentials"], "chosen with missing apps");
        assert!(d.to_remove().is_empty());
        d.sel = 2;
        d.enter();
        d.sel = 0;
        d.enter(); // untick desktop: a chosen one, so it is removed
        assert_eq!(d.to_install(), ["essentials", "recommended"]);
        assert_eq!(d.to_remove(), ["tetron-wm-tools"]);
        d.sel = d.apply_row();
        assert_eq!(d.enter(), Outcome::Plan, "Settings asks what removing takes");
        assert_eq!(d.confirm_with(Some(RemovePlan { debs: vec![], apps: vec!["ncdu".into()] })), Outcome::None, "not apt: no download size");
        let c = d.confirm.as_ref().unwrap();
        assert_eq!(c.adding.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["tmux", "opencode", "lazygit", "glow"], "tmux once");
        assert!(c.lines.contains(&"  ncdu".to_string()) && c.lines.contains(&"  glow (release download)".to_string()), "{:?}", c.lines);
        assert_eq!(d.enter(), Outcome::None, "focus starts on Cancel");
        assert!(d.confirm.is_none());
        d.enter();
        d.confirm_with(None);
        d.side();
        assert_eq!(d.enter(), Outcome::Apply { install: vec!["essentials".into(), "recommended".into()], remove: vec!["tetron-wm-tools".into()], scripts: true });
    }

    #[test]
    fn the_box_leaves_out_the_apps_with_their_own_installers() {
        let mut d = dlg(false);
        d.sel = d.checkbox_row();
        d.enter();
        assert!(!d.scripts);
        assert_eq!(d.adding().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["tmux"]);
        // essentials missing only opencode: with the box unticked there is nothing to do.
        d.colls[1].missing.remove(0);
        assert!(d.to_install().is_empty());
        d.sel = d.apply_row();
        assert_eq!(d.enter(), Outcome::None);
        assert!(text(&d, 120, 30).contains("Nothing to change."));
    }

    #[test]
    fn apt_host_asks_for_the_download_size_of_packages_only() {
        let mut d = dlg(true);
        d.sel = d.apply_row();
        assert_eq!(d.enter(), Outcome::Plan);
        assert_eq!(d.confirm_with(Some(RemovePlan::default())), Outcome::Download);
        assert_eq!(d.download_pkgs(), ["tmux"], "opencode has its own installer");
        assert_eq!(d.confirm.as_ref().unwrap().download, Download::Computing);
        d.set_download(Some(crate::packaging::InstallEstimate { download: 5_000_000, grow: 0 }));
        assert_eq!(d.confirm.as_ref().unwrap().download, Download::Known(5_000_000));
        assert_eq!(d.esc(), Outcome::None, "Esc goes back to the choices");
        assert_eq!(d.esc(), Outcome::Close);
    }

    #[test]
    fn live_session_says_the_room_and_warns_when_it_does_not_fit() {
        let squash = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut d = dlg(true);
        d.set_live_free(Some(2_000_000_000));
        d.sel = d.apply_row();
        d.enter();
        d.confirm_with(None);
        assert!(squash(text(&d, 120, 30)).contains("which a collection can exceed"), "size not known yet");
        // tmux (apt) and opencode (150 MB): 300 + 1500 + 150 MB.
        d.set_download(Some(crate::packaging::InstallEstimate { download: 300_000_000, grow: 1_500_000_000 }));
        let s = squash(text(&d, 120, 30));
        assert!(s.contains("about 2000 MB free, this needs about 1950 MB") && !s.contains("NOT ENOUGH"), "fits: {s}");
        d.set_live_free(Some(1_500_000_000));
        assert!(squash(text(&d, 120, 30)).contains("NOT ENOUGH ROOM"));
        d.set_live_free(None);
        assert!(!squash(text(&d, 120, 30)).contains("Live session"));
    }

    #[test]
    fn renders_choices_and_confirmation() {
        let mut d = dlg(true);
        let s = text(&d, 120, 30);
        assert!(s.contains("Chosen: tetron-wm-tools, essentials, 2 missing"), "{s}");
        assert!(s.contains("[x] tetron-wm tools all installed") && s.contains("[x] Essentials      2 missing"), "{s}");
        assert!(s.contains("[ ] Recommended     10 apps") && s.contains("[ Apply ]") && s.contains("[x] also"), "{s}");
        d.sel = 2;
        d.enter();
        let s = text(&d, 120, 30);
        assert!(s.contains("[x] Recommended     3 to add"), "{s}");
        d.sel = 1;
        d.side();
        d.side(); // essentials off then on: recommended stays
        d.sel = 3;
        let s = text(&d, 120, 30);
        assert!(s.contains("Extras: The extras apps; advises extras") || s.contains("Extras: The extras apps. "), "{s}");
        d.sel = 0;
        d.side();
        assert!(text(&d, 120, 30).contains("[ ] tetron-wm tools remove"));
        d.sel = 2;
        assert!(text(&d, 120, 30).contains("advises tetron-wm-tools, not ticked"), "the advised one left out is named");
        d.sel = d.apply_row();
        d.enter();
        d.confirm_with(Some(RemovePlan { debs: vec![], apps: vec![] }));
        d.set_download(Some(crate::packaging::InstallEstimate { download: 42_000_000, grow: 0 }));
        let s = text(&d, 120, 30);
        assert!(s.contains("Apply: 4 apps to add, download about 42 MB; remove tetron-wm-tools"), "{s}");
        assert!(s.contains("opencode (its own installer)") && s.contains("nothing tetron-appstore installed") && s.contains("[ Install ]"), "{s}");
    }

    #[test]
    fn remove_only_shows_a_remove_button() {
        let mut d = dlg(false);
        d.colls[1].missing.clear();
        d.sel = 0;
        d.enter();
        d.sel = d.apply_row();
        assert_eq!(d.enter(), Outcome::Plan);
        d.confirm_with(Some(RemovePlan { debs: vec!["tetron-wm-desktop".into()], apps: vec![] }));
        let s = text(&d, 120, 30);
        assert!(s.contains("[ Remove ]") && s.contains("tetron-wm-desktop") && !s.contains("network"), "{s}");
    }

    #[test]
    fn wrap_breaks_between_words_and_fit_marks_a_cut() {
        assert_eq!(wrap("one two three four", 9), ["one two", "three", "four"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 5), [""]);
        assert_eq!(fit("abcdef", 4), "abc\u{2026}");
        assert_eq!(fit("abc", 4), "abc");
        assert_eq!(title("recommended"), "Recommended");
        assert_eq!(title("tetron-wm-tools"), "tetron-wm tools");
    }

    /// At the width Settings gives the dialog no word is cut.
    #[test]
    fn narrow_panel_wraps_instead_of_cutting() {
        let (w, h) = (60, 30);
        let d = dlg(true);
        let mut b = CellBuffer::new(w, h);
        d.render(&mut b, 4, w, h);
        let s = (0..h).map(|y| (0..w).filter_map(|x| b.get(x, y).map(|c| c.ch)).collect::<String>()).collect::<Vec<_>>().join("\n");
        for word in "Space or Enter ticks; sudo asks for your password. Esc closes.".split_whitespace() {
            assert!(s.split_whitespace().any(|x| x == word), "{word} missing in\n{s}");
        }
        assert!(!s.contains('\u{2026}'), "{s}");
    }

    /// The confirmation shows what will change: the list scrolls by line, by page and with the
    /// wheel, and OK stays off until the last line has been on screen.
    #[test]
    fn the_confirmation_list_scrolls_and_ok_waits_for_the_end_of_it() {
        let missing: Vec<App> = (0..60).map(|i| app(&format!("app{i:02}"), "package")).collect();
        let mut d = AppsDlg::new(vec![coll("recommended", &[], false, missing)], false);
        d.enter(); // tick
        d.sel = d.apply_row();
        assert_eq!(d.enter(), Outcome::Plan);
        d.confirm_with(None);
        let s = text(&d, 80, 20);
        assert!(s.contains("app00") && !s.contains("app59") && s.contains("of 61"), "{s}");
        d.side();
        assert_eq!(d.enter(), Outcome::None, "OK waits for the end of the list");
        let before = text(&d, 80, 20);
        d.down();
        assert_ne!(text(&d, 80, 20), before, "Down scrolls");
        d.wheel(-1);
        d.wheel(1);
        for _ in 0..20 {
            d.page(true);
            let _ = text(&d, 80, 20);
        }
        assert!(text(&d, 80, 20).contains("app59"));
        assert!(matches!(d.enter(), Outcome::Apply { .. }), "OK works once the end was shown");
    }
}
