use crate::cell::Rgba;
use crate::compositor::CellChange;
use crate::display::{ClientCaps, ColorDepth, VGA16};
use std::io::{Write, Stdout};

/// Terminal capability flags detected from environment variables.
///
/// Used by [`frame_to_ansi`] to choose the right SGR color encoding,
/// and by [`Terminal`] to enable pixel-accurate mouse if the terminal supports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    /// How many colours to emit: mono (attributes only), 16, 256 or truecolor.
    pub depth: ColorDepth,
    /// A bare kernel VT (`TERM=linux`): 8 background colours, PSF fonts.
    pub vt: bool,
    /// Whether the terminal supports SGR 1016 pixel-position mouse events (Kitty / WezTerm / Ghostty).
    pub pixel_mouse: bool,
    /// Whether the terminal supports the Kitty graphics protocol (for images).
    pub kitty_graphics: bool,
}

impl Caps {
    /// Detect capabilities from the environment. Uses `TERM_PROGRAM` (set locally)
    /// **and** `TERM` — the latter is forwarded over SSH (e.g. `xterm-ghostty`,
    /// `xterm-kitty`, `wezterm`), so graphics still work in a remote session where
    /// `TERM_PROGRAM`/`COLORTERM` are stripped.
    pub fn detect() -> Caps {
        let ct = std::env::var("COLORTERM").unwrap_or_default();
        let term_program = std::env::var("TERM_PROGRAM").unwrap_or_default();
        let term = std::env::var("TERM").unwrap_or_default();
        let known = known_graphics_terminal(&term_program, &term);
        // Manual override: `TETRON_WM_GRAPHICS=1` forces graphics on when detection
        // can't see the terminal (e.g. SSH with TERM stripped to xterm-256color).
        let force = std::env::var("TETRON_WM_GRAPHICS").map(|v| v != "0").unwrap_or(false);
        let graphics = known || force;
        // Known terminals are all truecolor; otherwise trust COLORTERM, or detect
        // kmscon (truecolor on a bare console, but TERM=xterm-256color + no
        // COLORTERM, so env detection alone misses it).
        let auto_truecolor =
            graphics || ct.contains("truecolor") || ct.contains("24bit") || under_kmscon();
        let depth = detect_depth(
            std::env::var("TETRON_WM_COLORS").ok().as_deref(),
            std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
            &term,
            truecolor_override().unwrap_or(auto_truecolor),
        );
        Caps { depth, vt: term == "linux", pixel_mouse: graphics, kitty_graphics: graphics }
    }

    /// Whether 24-bit SGR is emitted (kept for call sites that only care about that).
    pub fn truecolor(&self) -> bool {
        self.depth == ColorDepth::TrueColor
    }

    /// What the daemon needs to know about this display (sent on attach).
    pub fn client_caps(&self) -> ClientCaps {
        // `fullscreen = false` skips the probes (fb0, DRM, waiter) altogether.
        let (vt_console, hw, waiter) = if crate::config::Config::load().fullscreen {
            (on_vt(), crate::fullscreen::Hw::detect(), crate::fullscreen::waiter_available())
        } else {
            (false, crate::fullscreen::Hw::default(), false)
        };
        ClientCaps { colors: self.depth, vt: self.vt, kitty_graphics: self.kitty_graphics, image_layers: self.kitty_graphics && image_layers_env(), cell_px: cell_px(), packed_cells: false, fb_console: fb_console(), vt_console, fb_device: hw.fb, drm_device: hw.drm, fullscreen_waiter: waiter, colors_forced: colors_forced(), console_zoom: false }
    }
}

/// Whether the terminal draws Kitty images placed below cell backgrounds under
/// them (the spec's z bands): VTium, kitty and Ghostty do. WezTerm is left out
/// until tested. `TETRON_WM_IMAGE_LAYERS=1` or `0` overrides the detection.
pub fn image_layers_terminal(term_program: &str, term: &str) -> bool {
    matches!(term_program, "kitty" | "ghostty" | "vtium")
        || ["ghostty", "kitty", "vtium"].iter().any(|t| term.contains(t))
}

fn image_layers_env() -> bool {
    match std::env::var("TETRON_WM_IMAGE_LAYERS").ok().as_deref().map(str::trim) {
        Some("1") => true,
        Some("0") => false,
        _ => image_layers_terminal(
            &std::env::var("TERM_PROGRAM").unwrap_or_default(),
            &std::env::var("TERM").unwrap_or_default(),
        ),
    }
}

/// One cell's pixel size from TIOCGWINSZ on stdout, (0, 0) when unknown.
pub fn cell_px() -> (u16, u16) {
    // SAFETY: TIOCGWINSZ fills a winsize; a zeroed one is a valid starting value.
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    if unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) } != 0 || ws.ws_col == 0 || ws.ws_row == 0 {
        return (0, 0);
    }
    (ws.ws_xpixel / ws.ws_col, ws.ws_ypixel / ws.ws_row)
}

/// Whether `TERM_PROGRAM` or `TERM` names a terminal with Kitty graphics,
/// SGR 1016 pixel mouse and truecolor: kitty, WezTerm, Ghostty, and VTium (the
/// DRM console, `TERM_PROGRAM=vtium`, `TERM=xterm-vtium`).
pub fn known_graphics_terminal(term_program: &str, term: &str) -> bool {
    matches!(term_program, "kitty" | "WezTerm" | "ghostty" | "vtium")
        || ["ghostty", "kitty", "wezterm", "vtium"].iter().any(|t| term.contains(t))
}

/// Whether `TETRON_WM_COLORS` names a depth (it then wins over the setting).
fn colors_forced() -> bool {
    std::env::var("TETRON_WM_COLORS").ok().as_deref().and_then(ColorDepth::parse).is_some()
}

/// Whether this client's terminal is a plain kernel console that a full-screen
/// program (fbi, mpv --vo=drm) can take over: the VT ioctl answers on stdin (it
/// fails on the pty of kmscon, a GUI terminal, ssh or tmux, where they draw to
/// a hidden buffer) and `/dev/fb0` is writable. Which programs exist is checked
/// per action.
pub fn fb_console() -> bool {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: a NUL-terminated path literal.
        let fb = unsafe { libc::access(c"/dev/fb0".as_ptr(), libc::W_OK) } == 0;
        on_vt() && fb
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Whether stdin is a kernel VT: the VT ioctl answers (it fails on the pty of
/// kmscon, a GUI terminal, ssh or tmux).
pub fn on_vt() -> bool {
    #[cfg(target_os = "linux")]
    {
        const VT_GETSTATE: u64 = 0x5603;
        let mut state = [0u16; 3]; // struct vt_stat
        // SAFETY: VT_GETSTATE writes a 3 x u16 vt_stat into `state`; any fd is safe to probe.
        unsafe { libc::ioctl(0, VT_GETSTATE as _, state.as_mut_ptr()) == 0 }
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Resolve the colour depth from its signals, strongest first:
///
/// 1. `TETRON_WM_COLORS` (`mono|16|256|truecolor`; `auto` or junk falls through).
/// 2. `NO_COLOR` (non-empty, per no-color.org) means mono.
/// 3. `TERM`: `dumb`/`vt100`-class terminals are mono; the kernel VT (`linux`) is 16.
/// 4. Otherwise truecolor if detected or forced (`TETRON_WM_TRUECOLOR`/config), else 256.
///
/// Pure (the caller reads the environment) so every branch is unit-tested.
pub fn detect_depth(colors: Option<&str>, no_color: bool, term: &str, truecolor: bool) -> ColorDepth {
    if let Some(d) = colors.and_then(ColorDepth::parse) {
        return d;
    }
    if no_color {
        return ColorDepth::Mono;
    }
    if matches!(term, "dumb" | "vt52" | "vt100" | "vt102" | "vt220" | "vt320" | "xterm-mono") || term.ends_with("-m") {
        return ColorDepth::Mono;
    }
    if term == "linux" {
        return ColorDepth::Ansi16;
    }
    if truecolor { ColorDepth::TrueColor } else { ColorDepth::Ansi256 }
}

/// Whether an ancestor process is `kmscon`. kmscon renders truecolor (and, on
/// the maintained line, mouse) on a bare console, but sets `TERM=xterm-256color`
/// with no `COLORTERM`, so env-based detection misses it. The session's shell
/// and this client run under the kmscon process, so walk `/proc` up the parent
/// chain and look for it. Linux-only and cheap (the chain is a few hops:
/// client ← login ← kmscon); bounded so a cycle can never spin.
#[cfg(target_os = "linux")]
fn under_kmscon() -> bool {
    let mut pid = std::process::id();
    for _ in 0..16 {
        if pid <= 1 {
            break;
        }
        if std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .map(|c| c.trim() == "kmscon")
            .unwrap_or(false)
        {
            return true;
        }
        let ppid = std::fs::read_to_string(format!("/proc/{pid}/status"))
            .ok()
            .and_then(|s| {
                s.lines()
                    .find_map(|l| l.strip_prefix("PPid:"))
                    .and_then(|v| v.trim().parse::<u32>().ok())
            });
        match ppid {
            Some(p) => pid = p,
            None => break,
        }
    }
    false
}
#[cfg(not(target_os = "linux"))]
fn under_kmscon() -> bool {
    false
}

/// Explicit truecolor choice: the `TETRON_WM_TRUECOLOR` env var (`1/true/yes/on`
/// vs `0/false/no/off`) takes priority over the `truecolor` config key. `None`
/// means "auto-detect".
pub(crate) fn truecolor_override() -> Option<bool> {
    if let Some(v) = std::env::var_os("TETRON_WM_TRUECOLOR") {
        let v = v.to_string_lossy().trim().to_ascii_lowercase();
        if !v.is_empty() {
            return Some(matches!(v.as_str(), "1" | "true" | "yes" | "on"));
        }
    }
    crate::config::Config::load().truecolor
}

// ── Pure color helpers ────────────────────────────────────────────────────────

/// Below this WCAG contrast ratio a 16-colour fg/bg pair is unreadable (the
/// quantizer can map distinct theme colours onto the same or adjacent VGA
/// entries), so the fg is replaced by black or bright white. 2.0 keeps the
/// usual dark-grey-on-black "dim" text (2.8) and catches grey-on-grey (1.0).
const MIN_CONTRAST_16: f64 = 2.0;

/// A background at least this bright reads as "highlighted" in mono mode and is
/// drawn as reverse video (selection, focused title, an app's status bar).
const MONO_REVERSE_LUM: f64 = 0.2;

/// Push the colour SGR parameters (and, for mono, the attributes that stand in
/// for colour) for one cell onto `sgr`, each with a leading `;`. Written in
/// place because this runs for every changed cell.
fn push_colors(fg: Rgba, bg: Rgba, caps: &Caps, sgr: &mut String) {
    use std::fmt::Write as _;
    match caps.depth {
        ColorDepth::TrueColor => {
            // On a bare VT the kernel reduces this to 16 colours itself.
            let fg = if caps.vt {
                kernel_readable_fg(fg, fg, bg)
            } else {
                fg
            };
            if bg == Rgba::TERM_BG {
                let _ = write!(sgr, ";38;2;{};{};{};49", fg.r, fg.g, fg.b);
            } else {
                let _ = write!(sgr, ";38;2;{};{};{};48;2;{};{};{}", fg.r, fg.g, fg.b, bg.r, bg.g, bg.b);
            }
        }
        ColorDepth::Ansi256 => {
            let (mut fi, mut bi) = (ansi256(fg), ansi256(bg));
            if caps.vt {
                // The kernel decodes cube indices at about half brightness, so
                // mid colours lose their hue (teal #008080 -> index 30 -> black
                // background). When the index would show differently from the
                // colour itself, send the basic index (0-15) the kernel reads
                // as exactly that colour: still a valid 256-colour code.
                if kernel_bg(kernel_rgb_256(bi)) != kernel_bg(bg) {
                    bi = kernel_bg(bg);
                }
                if kernel_fg(kernel_rgb_256(fi)) != kernel_fg(fg) {
                    fi = kernel_fg(fg);
                }
                // Then guard on the colours the kernel will derive from them.
                let g = kernel_readable_fg(fg, kernel_rgb_256(fi), kernel_rgb_256(bi));
                if g != fg {
                    fi = ansi256(g);
                }
            }
            let _ = write!(sgr, ";38;5;{fi};48;5;{bi}");
        }
        ColorDepth::Ansi16 => {
            // A bare VT has only the dark half for backgrounds (SGR 40-47);
            // terminals forced to 16 colours also take 100-107.
            let bi = ansi16(bg, if caps.vt { 8 } else { 16 });
            let fi = readable_fg16(ansi16(fg, 16), bi);
            let _ = write!(sgr, ";{};{}", if fi < 8 { 30 + fi } else { 90 + fi - 8 }, if bi < 8 { 40 + bi } else { 100 + bi - 8 });
        }
        ColorDepth::Mono => {
            // No colour at all: brightness becomes attributes. A light
            // background is a highlight (reverse video); on normal cells a dark
            // fg is secondary text (dim) and a near-white fg is emphasis (bold).
            if crate::theme::luminance(bg) >= MONO_REVERSE_LUM {
                sgr.push_str(";7");
            } else {
                let l = crate::theme::luminance(fg);
                if l < 0.3 {
                    sgr.push_str(";2");
                } else if l > 0.9 {
                    sgr.push_str(";1");
                }
            }
        }
    }
}

// ── The kernel VT's own reduction ─────────────────────────────────────────────
//
// A bare Linux console accepts 256-colour and truecolor SGR (honoured when the
// user forces `TETRON_WM_COLORS=256|truecolor`) but shows only 16 colours, 8 as
// backgrounds. It reduces them with a crude rule (`drivers/tty/vt/vt.c`:
// `rgb_from_256`, `rgb_foreground`, `rgb_background`), which can land text and
// background on the same colour (the `windows` theme's grey dim text on white
// became grey on grey). These mirror that rule so the contrast guard can run on
// what the kernel will actually show.

/// The RGB the kernel derives from xterm-256 index `i`.
fn kernel_rgb_256(i: u8) -> Rgba {
    let i = i as u32;
    let v = |on: bool, hi: u32, lo: u32| if on { hi } else { lo } as u8;
    match i {
        0..=7 => Rgba::rgb(v(i & 1 != 0, 0xaa, 0), v(i & 2 != 0, 0xaa, 0), v(i & 4 != 0, 0xaa, 0)),
        8..=15 => Rgba::rgb(v(i & 1 != 0, 0xff, 0x55), v(i & 2 != 0, 0xff, 0x55), v(i & 4 != 0, 0xff, 0x55)),
        16..=231 => {
            let n = i - 16;
            Rgba::rgb((n / 36 * 85 / 2) as u8, (n / 6 % 6 * 85 / 2) as u8, (n % 6 * 85 / 2) as u8)
        }
        _ => {
            let g = (i * 10 - 2312) as u8;
            Rgba::rgb(g, g, g)
        }
    }
}

/// The 16-colour index (ANSI order) the kernel shows for foreground `c`: a
/// channel is on above half the brightest channel; bright above 0xaa; a
/// dim grey becomes bright black.
fn kernel_fg(c: Rgba) -> u8 {
    let max = c.r.max(c.g).max(c.b);
    let hue = (c.r > max / 2) as u8 | ((c.g > max / 2) as u8) << 1 | ((c.b > max / 2) as u8) << 2;
    if hue == 7 && max <= 0x55 {
        8
    } else if max > 0xaa {
        hue + 8
    } else {
        hue
    }
}

/// The background index (0-7, ANSI order) the kernel shows for `c`: each
/// channel on at 128 or above ("errs on the dark side").
fn kernel_bg(c: Rgba) -> u8 {
    (c.r >= 0x80) as u8 | ((c.g >= 0x80) as u8) << 1 | ((c.b >= 0x80) as u8) << 2
}

/// `fg` unless the kernel's reduction of (`kfg`, `kbg`), the RGB it derives
/// from what we send, is unreadable; then black or white.
fn kernel_readable_fg(fg: Rgba, kfg: Rgba, kbg: Rgba) -> Rgba {
    let (fi, bi) = (kernel_fg(kfg), kernel_bg(kbg));
    match readable_fg16(fi, bi) {
        f if f == fi => fg,
        0 => Rgba::rgb(0, 0, 0),
        _ => Rgba::rgb(255, 255, 255),
    }
}

/// The VGA colour of palette index `i`.
fn vga(i: u8) -> Rgba {
    VGA16[i as usize]
}

/// Contrast guard for 16 colours: keep `fi` if it reads on `bi`, else switch to
/// whichever of black (0) or bright white (15) contrasts more.
fn readable_fg16(fi: u8, bi: u8) -> u8 {
    let bg = vga(bi);
    if crate::theme::contrast(vga(fi), bg) >= MIN_CONTRAST_16 {
        return fi;
    }
    if crate::theme::contrast(vga(0), bg) >= crate::theme::contrast(vga(15), bg) { 0 } else { 15 }
}

/// Nearest VGA palette index among the first `n` entries (8 for backgrounds, which
/// can not use the bright half on a VT; 16 for foregrounds).
fn ansi16(c: Rgba, n: usize) -> u8 {
    let (r, g, b) = (c.r as i32, c.g as i32, c.b as i32);
    (0..n)
        .min_by_key(|&i| {
            let p = VGA16[i];
            let (pr, pg, pb) = (p.r as i32, p.g as i32, p.b as i32);
            (r - pr).pow(2) + (g - pg).pow(2) + (b - pb).pow(2)
        })
        .unwrap_or(0) as u8
}

/// Map an [`Rgba`] color to the nearest xterm 256-color index.
///
/// Near-grey colors use the 24-step grayscale ramp (232–255), which has far
/// finer dark-grey resolution than the 6×6×6 color cube — without this, dark
/// greys collapse to black. Other colors use the cube (indices 16–231).
fn ansi256(c: Rgba) -> u8 {
    let (r, g, b) = (c.r as i32, c.g as i32, c.b as i32);
    if (r - g).abs() < 12 && (g - b).abs() < 12 && (r - b).abs() < 12 {
        let grey = (r + g + b) / 3;
        if grey < 4 {
            return 16; // pure black
        }
        if grey > 246 {
            return 231; // pure white
        }
        // Grayscale ramp index n (0..=23) has value 8 + 10*n.
        return (232 + ((grey - 8).clamp(0, 238) / 10)) as u8;
    }
    let q = |v: u8| -> u32 { v as u32 * 5 / 255 };
    (16 + 36 * q(c.r) + 6 * q(c.g) + q(c.b)) as u8
}

// ── Pure ANSI frame writer ────────────────────────────────────────────────────

/// Whether every terminal advances the cursor exactly one column after printing
/// `c`: printable ASCII, Latin-1, box drawing, block elements and braille. Only
/// after these does [`frame_to_ansi`] trust its own idea of the cursor column;
/// emoji, CJK and the rest have widths terminals disagree on, so the next cell
/// after one of them is positioned absolutely.
fn advances_one(c: char) -> bool {
    matches!(c as u32, 0x20..=0x7E | 0xA1..=0xAC | 0xAE..=0xFF | 0x2500..=0x259F | 0x2800..=0x28FF)
}

/// Move the cursor to 0-based (`x`, `y`) with the shortest sequence, given the
/// cursor position `at` if known: nothing when it is already there, CUF or CHA
/// on the same row, else CUP (`ESC[rowH` alone for column 1).
fn push_move(s: &mut String, x: i32, y: i32, at: Option<(i32, i32)>) {
    use std::fmt::Write as _;
    match at {
        Some((cx, cy)) if cy == y && cx == x => {}
        // CUF (`ESC[C` moves one, `ESC[nC` n) when no longer than CHA.
        Some((cx, cy)) if cy == y && x > cx && (x - cx == 1 || digits(x - cx) <= digits(x + 1)) => {
            if x - cx == 1 { s.push_str("\x1b[C") } else { let _ = write!(s, "\x1b[{}C", x - cx); }
        }
        Some((_, cy)) if cy == y => {
            let _ = write!(s, "\x1b[{}G", x + 1);
        }
        _ if x == 0 => {
            let _ = write!(s, "\x1b[{}H", y + 1);
        }
        _ => {
            let _ = write!(s, "\x1b[{};{}H", y + 1, x + 1);
        }
    }
}

fn digits(n: i32) -> u32 {
    n.max(1).ilog10() + 1
}

/// Convert a list of [`CellChange`]s into an ANSI byte string ready for `stdout`.
///
/// For each changed cell: a cursor move unless the cursor is already there
/// (consecutive cells on a row need none), and the SGR unless it is the same as
/// the previous cell's; then a final SGR reset. Every SGR starts with a reset
/// (`ESC[0;…m`), so a cell's look never depends on what came before it.
/// Row/column positions are 1-based as required by the VT100 standard.
///
/// This function is **pure** — it has no I/O side effects and can be unit-tested
/// without a real terminal.
///
/// Returns an empty string when `changes` is empty.
pub fn frame_to_ansi(changes: &[CellChange], caps: &Caps) -> String {
    if changes.is_empty() {
        return String::new();
    }
    // One allocation per frame (a truecolor cell is about 45 bytes), and two
    // reused parameter buffers: this cell's and the last one emitted.
    let mut s = String::with_capacity(changes.len() * 24 + 4);
    let mut sgr = String::with_capacity(48);
    let mut last = String::with_capacity(48);
    let mut have_last = false;
    // Where the terminal's cursor is, when we know for sure.
    let mut at: Option<(i32, i32)> = None;
    for ch in changes {
        // Continuation cell (right half of a double-width glyph): the glyph to its
        // left already covers this column, so skip it — painting it would erase the
        // glyph's right half.
        if ch.cell.ch == '\0' {
            continue;
        }
        push_move(&mut s, ch.x, ch.y, at);
        at = advances_one(ch.cell.ch).then_some((ch.x + 1, ch.y));
        let a = &ch.cell.attrs;
        sgr.clear();
        // Reverse video is applied here, by swapping the colours before they
        // are encoded, rather than sent as SGR 7: a kernel VT can not show a
        // bright background, so reversing bright text there gives a black
        // background (an invisible cursor or selection), and in mono SGR 7
        // would cancel the reverse that stands in for a light background.
        let (fg, bg) = if a.inverse { (ch.cell.bg, ch.cell.fg) } else { (ch.cell.fg, ch.cell.bg) };
        push_colors(fg, bg, caps, &mut sgr);
        if a.bold      { sgr.push_str(";1"); }
        if a.italic    { sgr.push_str(";3"); }
        if a.underline { sgr.push_str(";4"); }
        // `sgr` is empty or starts with `;`: `ESC[0m` or `ESC[0;…m`. Cursor
        // moves leave the SGR state alone, so an equal one is already in force.
        if !have_last || sgr != last {
            s.push_str("\x1b[0");
            s.push_str(&sgr);
            s.push('m');
            std::mem::swap(&mut sgr, &mut last);
            have_last = true;
        }
        s.push(ch.cell.ch);
    }
    s.push_str("\x1b[0m");
    s
}

/// Ask the terminal whether it supports the Kitty graphics protocol, by sending a
/// graphics query immediately followed by a Device-Attributes query as a sentinel.
/// Graphics-capable terminals reply `ESC _ G … ;OK ESC \` before the DA reply
/// (`ESC [ … c`); others just answer DA. Reads the reply with a short timeout, so
/// it never hangs. Must run in raw mode, before any other stdin reader starts.
fn probe_graphics(out: &mut Stdout) -> bool {
    use std::io::{Read, Write};
    // a=q queries support without displaying; t=d/f=24 = a 1×1 RGB payload.
    let _ = out.write_all(b"\x1b_Gi=4294967290,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c");
    let _ = out.flush();

    let start = std::time::Instant::now();
    let budget = std::time::Duration::from_millis(300);
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 256];
    let has = |hay: &[u8], n: &[u8]| hay.windows(n.len()).any(|w| w == n);
    loop {
        let elapsed = start.elapsed();
        if elapsed >= budget {
            break;
        }
        let remaining_ms = (budget - elapsed).as_millis() as libc::c_int;
        let mut pfd = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
        // SAFETY: a single valid pollfd on stdin with a finite timeout.
        let ready = unsafe { libc::poll(&mut pfd, 1, remaining_ms) };
        if ready <= 0 {
            break; // timeout or error
        }
        match std::io::stdin().lock().read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
        }
        // Stop once the DA reply (ends in 'c') has arrived.
        if has(&buf, b"\x1b[") && buf.contains(&b'c') {
            break;
        }
    }
    has(&buf, b"\x1b_G") && has(&buf, b"OK")
}

/// The display and base cell of a VTium console, in pixels: what the console
/// text size setting needs to pick the rows it asks VTium for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsoleGeom {
    /// The display the grid fills (`CSI 15 t`).
    pub display_px: (u32, u32),
    /// The cell at the vtium.conf size (`CSI 16 t`; VTium keeps reporting it
    /// while zoomed).
    pub base_cell_px: (u32, u32),
}

/// Whether `TERM_PROGRAM` or `TERM` names VTium.
pub fn is_vtium(term_program: &str, term: &str) -> bool {
    term_program == "vtium" || term.contains("vtium")
}

/// Parse the answers to `CSI 15 t` (`CSI 5 ; h ; w t`) and `CSI 16 t`
/// (`CSI 6 ; h ; w t`). Both must be there, non-zero.
pub fn parse_console_geom(buf: &[u8]) -> Option<ConsoleGeom> {
    let text = String::from_utf8_lossy(buf);
    let report = |kind: &str| -> Option<(u32, u32)> {
        let start = text.find(&format!("\x1b[{kind};"))? + 2 + kind.len() + 1;
        let end = start + text[start..].find('t')?;
        let mut it = text[start..end].split(';').map(|v| v.parse::<u32>().ok());
        let (h, w) = (it.next()??, it.next()??);
        (h > 0 && w > 0).then_some((w, h))
    };
    Some(ConsoleGeom { display_px: report("5")?, base_cell_px: report("6")? })
}

/// Ask a VTium console for its display and base cell size (`CSI 15 t`,
/// `CSI 16 t`, then DA1 as a sentinel), with a 300 ms budget like
/// [`probe_graphics`]. Must run in raw mode, before any other stdin reader.
fn probe_console_geom(out: &mut Stdout) -> Option<ConsoleGeom> {
    use std::io::Read;
    let _ = out.write_all(b"\x1b[15t\x1b[16t\x1b[c");
    let _ = out.flush();
    let start = std::time::Instant::now();
    let budget = std::time::Duration::from_millis(300);
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 256];
    while start.elapsed() < budget {
        let remaining_ms = (budget - start.elapsed()).as_millis() as libc::c_int;
        let mut pfd = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
        // SAFETY: a single valid pollfd on stdin with a finite timeout.
        if unsafe { libc::poll(&mut pfd, 1, remaining_ms) } <= 0 {
            break;
        }
        match std::io::stdin().lock().read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
        }
        // The DA1 reply (`CSI ? ... c`) comes last.
        if String::from_utf8_lossy(&buf).contains("\x1b[?") && buf.ends_with(b"c") {
            break;
        }
    }
    parse_console_geom(&buf).map(|g| remember_console_base(g, std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from)))
}

/// The geometry at the vtium.conf size. VTium reports the zoomed cell to
/// `CSI 16 t` once a program zoomed, so a client that attaches after a zoom
/// (a reload) can not measure the base itself: the first probe of the login
/// session writes it to `$XDG_RUNTIME_DIR/tetron-wm-console-base` (gone at
/// logout, when VTium also drops the zoom) and later ones read it back.
fn remember_console_base(probed: ConsoleGeom, runtime: Option<std::path::PathBuf>) -> ConsoleGeom {
    let Some(path) = runtime.map(|d| d.join("tetron-wm-console-base")) else { return probed };
    if let Some(g) = std::fs::read_to_string(&path).ok().as_deref().and_then(parse_console_base) {
        return g;
    }
    let (dw, dh) = probed.display_px;
    let (cw, ch) = probed.base_cell_px;
    let _ = std::fs::write(&path, format!("{dw} {dh} {cw} {ch}\n"));
    probed
}

/// Read `display_w display_h cell_w cell_h` as `remember_console_base` writes it.
fn parse_console_base(text: &str) -> Option<ConsoleGeom> {
    let v: Vec<u32> = text.split_whitespace().map(|t| t.parse().ok()).collect::<Option<_>>()?;
    match v[..] {
        [dw, dh, cw, ch] if dw > 0 && dh > 0 && cw > 0 && ch > 0 => Some(ConsoleGeom { display_px: (dw, dh), base_cell_px: (cw, ch) }),
        _ => None,
    }
}

// ── Terminal lifecycle ────────────────────────────────────────────────────────

/// Owns the raw-mode / alternate-screen / mouse-capture lifecycle.
///
/// Call [`Terminal::enter`] to initialise the terminal; the [`Drop`] implementation
/// tears it down automatically when the value goes out of scope.
///
/// # Note
/// The lifecycle code is not unit-tested (it requires a real PTY); it is exercised
/// through the main render loop. The pure rendering path ([`frame_to_ansi`]) is
/// fully unit-tested separately.
pub struct Terminal {
    out: Stdout,
    /// Detected terminal capabilities (truecolor, pixel mouse).
    pub caps: Caps,
    /// A VTium console's display and base cell, for the console text size.
    pub console: Option<ConsoleGeom>,
}

impl Terminal {
    /// Enter raw mode, switch to the alternate screen, enable mouse capture, and hide
    /// the cursor. Returns an initialised [`Terminal`] on success.
    pub fn enter() -> std::io::Result<Terminal> {
        use crossterm::{
            terminal,
            execute,
            event::EnableMouseCapture,
            cursor,
        };
        terminal::enable_raw_mode()?;
        let mut out = std::io::stdout();
        execute!(out, terminal::EnterAlternateScreen, EnableMouseCapture, cursor::Hide)?;
        use std::io::Write;
        write!(out, "\x1b[?1003h")?; // all-motion mouse tracking (for launcher hover)
        write!(out, "\x1b_Ga=d,d=A\x1b\\")?; // clear any orphaned graphics from a prior session
        out.flush()?;
        // Resolve graphics support: env detection first (cheap), else ask the
        // terminal directly — this is the only reliable signal over SSH, where
        // TERM_PROGRAM/COLORTERM are stripped.
        let mut caps = Caps::detect();
        if !caps.kitty_graphics && probe_graphics(&mut out) {
            caps.kitty_graphics = true;
            // A graphics terminal is truecolor, unless the depth was chosen
            // explicitly (TETRON_WM_COLORS / NO_COLOR / TETRON_WM_TRUECOLOR).
            let explicit = std::env::var("TETRON_WM_COLORS").ok().and_then(|v| ColorDepth::parse(&v)).is_some();
            if caps.depth == ColorDepth::Ansi256 && !explicit && truecolor_override().is_none() {
                caps.depth = ColorDepth::TrueColor;
            }
        }
        let term = std::env::var("TERM").unwrap_or_default();
        let console = if is_vtium(&std::env::var("TERM_PROGRAM").unwrap_or_default(), &term) {
            probe_console_geom(&mut out)
        } else {
            None
        };
        crate::dbg_log(&format!("console geometry: {console:?}"));
        crate::dbg_log(&format!(
            "caps: kitty_graphics={} colors={} vt={} term={} term_program={}",
            caps.kitty_graphics,
            caps.depth.name(),
            caps.vt,
            std::env::var("TERM").unwrap_or_default(),
            std::env::var("TERM_PROGRAM").unwrap_or_default(),
        ));
        Ok(Terminal { out, caps, console })
    }

    /// Return the current terminal size as `(columns, rows)`.
    pub fn size() -> std::io::Result<(i32, i32)> {
        let (c, r) = crossterm::terminal::size()?;
        Ok((c as i32, r as i32))
    }

    /// Encode `changes` as ANSI and flush them to stdout.
    pub fn write_frame(&mut self, changes: &[CellChange]) -> std::io::Result<()> {
        let s = frame_to_ansi(changes, &self.caps);
        self.out.write_all(s.as_bytes())?;
        self.out.flush()
    }
}

impl Drop for Terminal {
    /// Restore the terminal: disable mouse capture, leave the alternate screen, show
    /// the cursor, and disable raw mode. Errors are silently discarded (best-effort
    /// teardown at shutdown).
    fn drop(&mut self) {
        use crossterm::{
            terminal,
            execute,
            event::DisableMouseCapture,
            cursor,
        };
        use std::io::Write;
        let _ = write!(self.out, "\x1b[?1003l"); // disable all-motion mouse tracking
        let _ = execute!(
            self.out,
            DisableMouseCapture,
            terminal::LeaveAlternateScreen,
            cursor::Show
        );
        let _ = terminal::disable_raw_mode();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_geom_parses_vtium_reports_in_any_order() {
        let g = parse_console_geom(b"\x1b[6;14;7t\x1b[5;1080;1920t\x1b[?62;4c").unwrap();
        assert_eq!(g, ConsoleGeom { display_px: (1920, 1080), base_cell_px: (7, 14) });
        assert_eq!(parse_console_geom(b"\x1b[?62;4c"), None, "no reports (not VTium)");
        assert_eq!(parse_console_geom(b"\x1b[5;1080;1920t\x1b[?62c"), None, "cell missing");
        assert_eq!(parse_console_geom(b"\x1b[5;0;0t\x1b[6;14;7t"), None, "zero size");
        assert!(is_vtium("vtium", "xterm-256color"));
        assert!(is_vtium("", "xterm-vtium"));
        assert!(!is_vtium("", "xterm-256color"), "kmscon");
    }

    #[test]
    fn console_base_is_kept_from_the_first_probe_of_the_session() {
        let dir = std::env::temp_dir().join(format!("tetron-wm-console-base-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let base = ConsoleGeom { display_px: (1274, 798), base_cell_px: (7, 14) };
        let zoomed = ConsoleGeom { display_px: (1278, 782), base_cell_px: (9, 17) };
        assert_eq!(remember_console_base(base, Some(dir.clone())), base, "first probe: written");
        assert_eq!(remember_console_base(zoomed, Some(dir.clone())), base, "after a zoom: the base read back");
        assert_eq!(remember_console_base(zoomed, None), zoomed, "no runtime dir: the probe");
        std::fs::write(dir.join("tetron-wm-console-base"), "garbage").unwrap();
        assert_eq!(remember_console_base(zoomed, Some(dir.clone())), zoomed, "unreadable file: the probe");
        assert_eq!(parse_console_base("1 2 0 4"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn known_graphics_terminals_include_vtium() {
        assert!(known_graphics_terminal("vtium", "xterm-vtium"));
        assert!(known_graphics_terminal("", "xterm-vtium"), "TERM alone (ssh strips TERM_PROGRAM)");
        assert!(known_graphics_terminal("ghostty", "xterm-256color"));
        assert!(known_graphics_terminal("", "xterm-kitty"));
        assert!(!known_graphics_terminal("", "xterm-256color"), "kmscon, GNOME Terminal");
        assert!(!known_graphics_terminal("tmux", "tmux-256color"));
        assert!(!known_graphics_terminal("", "linux"));
    }

    #[test]
    fn image_layers_only_for_terminals_that_draw_the_below_background_band() {
        assert!(image_layers_terminal("vtium", "xterm-vtium"));
        assert!(image_layers_terminal("", "xterm-kitty"));
        assert!(image_layers_terminal("", "xterm-ghostty"));
        assert!(!image_layers_terminal("WezTerm", "xterm-256color"), "untested");
        assert!(!image_layers_terminal("", "xterm-256color"));
    }

    #[test]
    fn term_bg_becomes_sgr_49_in_truecolor() {
        let caps = Caps { depth: ColorDepth::TrueColor, vt: false, pixel_mouse: true, kitty_graphics: true };
        let mut s = String::new();
        push_colors(Rgba::rgb(1, 2, 3), Rgba::TERM_BG, &caps, &mut s);
        assert_eq!(s, ";38;2;1;2;3;49");
    }

    #[test]
    fn truecolor_env_override_wins_and_parses() {
        // Serialized within one test so the process-wide env var is deterministic.
        std::env::set_var("TETRON_WM_TRUECOLOR", "1");
        assert_eq!(truecolor_override(), Some(true));
        std::env::set_var("TETRON_WM_TRUECOLOR", "ON");
        assert_eq!(truecolor_override(), Some(true));
        std::env::set_var("TETRON_WM_TRUECOLOR", "0");
        assert_eq!(truecolor_override(), Some(false));
        std::env::set_var("TETRON_WM_TRUECOLOR", "false");
        assert_eq!(truecolor_override(), Some(false));
        std::env::remove_var("TETRON_WM_TRUECOLOR");
    }

    /// The `push_colors` before it wrote in place, kept as the reference.
    fn old_push_colors(fg: Rgba, bg: Rgba, caps: &Caps, sgr: &mut Vec<String>) {
        match caps.depth {
            ColorDepth::TrueColor => {
                let fg = if caps.vt { kernel_readable_fg(fg, fg, bg) } else { fg };
                sgr.push(format!("38;2;{};{};{}", fg.r, fg.g, fg.b));
                sgr.push(format!("48;2;{};{};{}", bg.r, bg.g, bg.b));
            }
            ColorDepth::Ansi256 => {
                let (mut fi, mut bi) = (ansi256(fg), ansi256(bg));
                if caps.vt {
                    if kernel_bg(kernel_rgb_256(bi)) != kernel_bg(bg) { bi = kernel_bg(bg); }
                    if kernel_fg(kernel_rgb_256(fi)) != kernel_fg(fg) { fi = kernel_fg(fg); }
                    let g = kernel_readable_fg(fg, kernel_rgb_256(fi), kernel_rgb_256(bi));
                    if g != fg { fi = ansi256(g); }
                }
                sgr.push(format!("38;5;{fi}"));
                sgr.push(format!("48;5;{bi}"));
            }
            ColorDepth::Ansi16 => {
                let bi = ansi16(bg, if caps.vt { 8 } else { 16 });
                let fi = readable_fg16(ansi16(fg, 16), bi);
                sgr.push(format!("{}", if fi < 8 { 30 + fi } else { 90 + fi - 8 }));
                sgr.push(format!("{}", if bi < 8 { 40 + bi } else { 100 + bi - 8 }));
            }
            ColorDepth::Mono => {
                if crate::theme::luminance(bg) >= MONO_REVERSE_LUM {
                    sgr.push("7".into());
                } else {
                    let l = crate::theme::luminance(fg);
                    if l < 0.3 { sgr.push("2".into()); } else if l > 0.9 { sgr.push("1".into()); }
                }
            }
        }
    }

    /// The `frame_to_ansi` before it wrote in place, kept as the reference.
    fn old_frame_to_ansi(changes: &[CellChange], caps: &Caps) -> String {
        if changes.is_empty() { return String::new(); }
        let mut s = String::new();
        for ch in changes {
            if ch.cell.ch == '\0' { continue; }
            s.push_str(&format!("\x1b[{};{}H", ch.y + 1, ch.x + 1));
            let a = &ch.cell.attrs;
            let mut sgr = Vec::with_capacity(4);
            let (fg, bg) = if a.inverse { (ch.cell.bg, ch.cell.fg) } else { (ch.cell.fg, ch.cell.bg) };
            old_push_colors(fg, bg, caps, &mut sgr);
            if a.bold { sgr.push("1".into()); }
            if a.italic { sgr.push("3".into()); }
            if a.underline { sgr.push("4".into()); }
            if sgr.is_empty() { s.push_str("\x1b[0m"); } else { s.push_str(&format!("\x1b[0;{}m", sgr.join(";"))); }
            s.push(ch.cell.ch);
        }
        s.push_str("\x1b[0m");
        s
    }

    const W: i32 = 200;
    const H: i32 = 50;

    /// Random frames shaped like the compositor's diffs: rows of same-styled
    /// runs with gaps, wide glyphs followed by their `\0` continuation, glyphs
    /// of every width class, the last column, and (every fourth frame) the
    /// changes shuffled so the cursor has to move backwards.
    fn random_frames(seed: u32, n: usize) -> Vec<Vec<CellChange>> {
        use crate::cell::{Cell, CellAttrs};
        let mut seed = seed;
        let mut rnd = move || { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); seed >> 8 };
        const GLYPHS: &[char] = &['a', 'Z', ' ', '~', 'é', 'ÿ', '\u{AD}', '─', '▀', '█', '⣿', '→', '●', '\u{301}', '\u{1F321}', '中'];
        (0..n).map(|f| {
            let mut out = Vec::new();
            for y in 0..H {
                if rnd() % 3 == 0 { continue; }
                let mut x = (rnd() % 8) as i32;
                while x < W {
                    let (r, q) = (rnd(), rnd());
                    let attrs = CellAttrs { bold: r & 1 != 0, italic: r & 2 != 0, underline: r & 4 != 0, inverse: r & 8 != 0, wrap: false };
                    let fg = Rgba::new(r as u8, (r >> 4) as u8, q as u8, 255);
                    let bg = Rgba::new((q >> 8) as u8, (q >> 2) as u8, (r >> 12) as u8, 255);
                    for _ in 0..1 + rnd() % 12 {
                        if x >= W { break; }
                        let k = rnd();
                        if k % 23 == 0 && x + 1 < W {
                            // A wide glyph and its continuation.
                            let wide = if k & 64 == 0 { '\u{1F4C1}' } else { '中' };
                            out.push(CellChange { x, y, cell: Cell { ch: wide, fg, bg, attrs } });
                            out.push(CellChange { x: x + 1, y, cell: Cell { ch: '\0', fg, bg, attrs } });
                            x += 2;
                            continue;
                        }
                        let ch = if k % 3 == 0 { GLYPHS[(k >> 4) as usize % GLYPHS.len()] } else { (b'!' + (k % 90) as u8) as char };
                        out.push(CellChange { x, y, cell: Cell { ch, fg, bg, attrs } });
                        x += 1;
                    }
                    x += (rnd() % 30) as i32 * (rnd() % 2) as i32;
                }
            }
            if f % 4 == 3 {
                for i in (1..out.len()).rev() {
                    let j = rnd() as usize % (i + 1);
                    out.swap(i, j);
                }
            }
            out
        }).collect()
    }

    /// The screen a terminal emulator shows after `frames` of output.
    fn screen(frames: &[String]) -> Vec<alacritty_terminal::term::cell::Cell> {
        use alacritty_terminal::index::{Column, Line};
        use alacritty_terminal::term::{test::TermSize, Config};
        use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
        let mut term = alacritty_terminal::Term::new(Config::default(), &TermSize::new(W as usize, H as usize), alacritty_terminal::event::VoidListener);
        let mut parser = Processor::<StdSyncHandler>::new();
        for f in frames {
            parser.advance(&mut term, f.as_bytes());
        }
        let g = term.grid();
        (0..H).flat_map(|y| (0..W).map(move |x| g[Line(y)][Column(x as usize)].clone())).collect()
    }

    #[test]
    fn coalesced_output_draws_the_same_screen_at_every_depth() {
        for depth in [ColorDepth::TrueColor, ColorDepth::Ansi256, ColorDepth::Ansi16, ColorDepth::Mono] {
            for vt in [false, true] {
                let caps = Caps { depth, vt, pixel_mouse: false, kitty_graphics: false };
                let frames = random_frames(7 + depth as u32 * 2 + vt as u32, 12);
                let (mut old, mut new) = (Vec::new(), Vec::new());
                for f in &frames {
                    let (o, n) = (old_frame_to_ansi(f, &caps), frame_to_ansi(f, &caps));
                    assert!(n.len() <= o.len(), "{depth:?} vt={vt}: never longer");
                    old.push(o);
                    new.push(n);
                    let (a, b) = (screen(&old), screen(&new));
                    if let Some(i) = (0..a.len()).find(|&i| a[i] != b[i]) {
                        panic!("{depth:?} vt={vt} frame {}: cell ({}, {}) old {:?} new {:?}", old.len(), i as i32 % W, i as i32 / W, a[i], b[i]);
                    }
                }
            }
        }
        let caps = Caps { depth: ColorDepth::TrueColor, vt: false, pixel_mouse: false, kitty_graphics: false };
        assert_eq!(frame_to_ansi(&[], &caps), "");
    }

    #[test]
    fn moves_use_the_shortest_form() {
        use crate::cell::Cell;
        let caps = Caps { depth: ColorDepth::Mono, vt: false, pixel_mouse: false, kitty_graphics: false };
        let c = |x, y, ch| CellChange { x, y, cell: Cell { ch, fg: Rgba::rgb(200, 200, 200), bg: Rgba::rgb(0, 0, 0), attrs: Default::default() } };
        // Consecutive: one move, one SGR. Gap of 1: CUF. Back: CHA. Next row at
        // column 1: row-only CUP. After a wide glyph the next cell is placed absolutely.
        let out = frame_to_ansi(&[c(3, 0, 'a'), c(4, 0, 'b'), c(6, 0, 'c'), c(0, 0, 'd'), c(0, 1, 'e'), c(5, 1, '中'), c(7, 1, 'f')], &caps);
        assert_eq!(out, "\x1b[1;4H\x1b[0mab\x1b[Cc\x1b[1Gd\x1b[2He\x1b[4C中\x1b[2;8Hf\x1b[0m");
    }

    /// `cargo test --release --lib frame_to_ansi_bytes -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn frame_to_ansi_bytes() {
        use crate::cell::Cell;
        let caps = Caps { depth: ColorDepth::TrueColor, vt: false, pixel_mouse: false, kitty_graphics: false };
        // `yes` filling a window: every cell one style.
        let plain: Vec<CellChange> = (0..W * H).map(|i| CellChange { x: i % W, y: i / W, cell: Cell {
            ch: b"the quick brown fox "[(i % 20) as usize] as char, fg: Rgba::rgb(220, 220, 220), bg: Rgba::rgb(20, 20, 30), attrs: Default::default() } }).collect();
        // A coloured redraw: a new style every 8 cells.
        let colour: Vec<CellChange> = (0..W * H).map(|i| CellChange { x: i % W, y: i / W, cell: Cell {
            ch: 'x', fg: Rgba::rgb((i / 8) as u8, 100, 200), bg: Rgba::rgb(10, (i / 56) as u8, 30), attrs: Default::default() } }).collect();
        let mixed = random_frames(3, 1).remove(0);
        for (name, f) in [("plain 200x50", &plain), ("colour runs of 8", &colour), ("random diff", &mixed)] {
            println!("{name}: {} cells, old {} B, new {} B", f.len(), old_frame_to_ansi(f, &caps).len(), frame_to_ansi(f, &caps).len());
        }
    }

    /// `cargo test --release --lib frame_to_ansi_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn frame_to_ansi_speed() {
        use crate::cell::Cell;
        let changes: Vec<CellChange> = (0..10_000).map(|i| CellChange { x: i % 200, y: i / 200, cell: Cell {
            ch: 'x', fg: Rgba::rgb(i as u8, 100, 200), bg: Rgba::rgb(10, (i / 7) as u8, 30), attrs: Default::default() } }).collect();
        let caps = Caps { depth: ColorDepth::TrueColor, vt: false, pixel_mouse: false, kitty_graphics: false };
        let n = 100;
        let t = std::time::Instant::now();
        for _ in 0..n { std::hint::black_box(old_frame_to_ansi(&changes, &caps)); }
        let a = t.elapsed() / n;
        let t = std::time::Instant::now();
        for _ in 0..n { std::hint::black_box(frame_to_ansi(&changes, &caps)); }
        let b = t.elapsed() / n;
        println!("10000 cells: old {a:?}, new {b:?}");
    }
}
