//! Kitty graphics and sixel capture for hosted PTY apps (A2). A streaming tap
//! separates graphics APC sequences (`ESC _ G … ESC \`) and sixel DCS sequences
//! (`ESC P … q … ESC \`) from text so the embedded emulator only sees text, and
//! decodes transmitted images for our compositor.

/// One captured graphics command: control key/value pairs + the raw payload.
#[derive(Clone, Debug, Default)]
pub struct GraphicsCmd {
    pub control: Vec<(char, String)>,
    pub payload: Vec<u8>,
    /// A sixel image: `payload` is the DCS body (`P1;P2;P3 q data`).
    pub sixel: bool,
}

impl GraphicsCmd {
    pub fn get(&self, key: char) -> Option<String> {
        self.control.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())
    }
    fn parse(control: &[u8], payload: Vec<u8>) -> Self {
        let s = String::from_utf8_lossy(control);
        let control = s
            .split(',')
            .filter_map(|kv| {
                let mut it = kv.splitn(2, '=');
                let k = it.next()?.trim();
                let v = it.next().unwrap_or("").trim();
                let kc = k.chars().next()?;
                Some((kc, v.to_string()))
            })
            .collect();
        GraphicsCmd { control, payload, sixel: false }
    }
}

/// Result of feeding a chunk: the non-graphics bytes (for the emulator) and any
/// completed graphics commands.
#[derive(Debug, Default)]
pub struct Split {
    pub passthrough: Vec<u8>,
    pub commands: Vec<GraphicsCmd>,
    /// For each command, the `passthrough` length when it ended: the emulator
    /// must have parsed exactly that much text for the cursor to be where the
    /// app drew it (text after the command in the same read moves the cursor).
    pub at: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum St {
    Text,        // normal bytes
    Esc,         // saw ESC, deciding
    MaybeApc,    // saw ESC _, peeking the marker
    GfxControl,  // inside ESC _ G, before ';' — accumulating control
    GfxPayload,  // after ';' — accumulating payload
    GfxEsc,      // inside graphics APC, saw ESC, expecting '\'
    OtherApc,    // a non-graphics APC, pass through, scan for ESC \
    OtherApcEsc, // in OtherApc, saw ESC
    Dcs,         // inside ESC P, accumulating the body
    DcsEsc,      // in Dcs, saw ESC, expecting '\'
}

/// Largest DCS body kept; a longer one is dropped (a sixel bomb or garbage).
const MAX_DCS: usize = 32 * 1024 * 1024;

/// A DCS body is sixel when its final byte is `q` with only digits and `;`
/// before it (DECRQSS `$q` and other DCS strings pass through).
fn is_sixel(body: &[u8]) -> bool {
    body.iter().position(|b| !(b.is_ascii_digit() || *b == b';')).is_some_and(|i| body[i] == b'q')
}

/// Streaming graphics separator. Holds partial-APC state across `feed` calls.
pub struct GraphicsTap {
    st: St,
    control: Vec<u8>,
    payload: Vec<u8>,
    other: Vec<u8>, // buffered non-graphics APC bytes (incl. introducer) to pass through
    dcs: Vec<u8>,   // DCS body after ESC P
}

impl Default for GraphicsTap {
    fn default() -> Self { Self::new() }
}

impl GraphicsTap {
    pub fn new() -> Self {
        Self { st: St::Text, control: Vec::new(), payload: Vec::new(), other: Vec::new(), dcs: Vec::new() }
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Split {
        let mut out = Split::default();
        self.feed_into(bytes, &mut out);
        out
    }

    /// Whether `feed(bytes)` would pass `bytes` through unchanged and leave the
    /// tap in its text state: no sequence is pending and the chunk holds no
    /// `ESC _` or `ESC P` nor a trailing ESC that could start one. The reader then hands
    /// the chunk to the emulator directly, skipping the copy.
    pub fn passes_through(&self, bytes: &[u8]) -> bool {
        self.st == St::Text
            && bytes.last() != Some(&0x1b)
            && !memchr::memchr_iter(0x1b, bytes).any(|i| matches!(bytes.get(i + 1), Some(b'_' | b'P')))
    }

    /// [`feed`](Self::feed) into a caller-owned `Split`, cleared first, so a
    /// reader loop reuses its buffers instead of allocating per read.
    pub fn feed_into(&mut self, bytes: &[u8], out: &mut Split) {
        out.passthrough.clear();
        out.commands.clear();
        out.at.clear();
        // Bulk runs: text, payload and other-APC bytes are copied up to the
        // next ESC in one go; only ESC and what follows it go byte by byte.
        let run_to = |i: usize| memchr::memchr(0x1b, &bytes[i..]).map_or(bytes.len(), |n| i + n);
        let mut i = 0;
        while i < bytes.len() {
            match self.st {
                St::Text => {
                    let e = run_to(i);
                    out.passthrough.extend_from_slice(&bytes[i..e]);
                    i = e;
                    if i == bytes.len() { break; }
                }
                St::GfxPayload => {
                    let e = run_to(i);
                    self.payload.extend_from_slice(&bytes[i..e]);
                    i = e;
                    if i == bytes.len() { break; }
                }
                St::OtherApc => {
                    let e = run_to(i);
                    self.other.extend_from_slice(&bytes[i..e]);
                    i = e;
                    if i == bytes.len() { break; }
                }
                St::Dcs => {
                    let e = run_to(i);
                    if self.dcs.len() <= MAX_DCS { self.dcs.extend_from_slice(&bytes[i..e]); }
                    i = e;
                    if i == bytes.len() { break; }
                }
                _ => {}
            }
            let b = bytes[i];
            i += 1;
            match self.st {
                St::Text => {
                    if b == 0x1b { self.st = St::Esc; } else { out.passthrough.push(b); }
                }
                St::Esc => {
                    if b == b'_' { self.st = St::MaybeApc; }
                    else if b == b'P' { self.dcs.clear(); self.st = St::Dcs; }
                    else {
                        // not an APC: emit the ESC and this byte as text
                        out.passthrough.push(0x1b);
                        if b == 0x1b { self.st = St::Esc; } else { out.passthrough.push(b); self.st = St::Text; }
                    }
                }
                St::MaybeApc => {
                    if b == b'G' {
                        self.control.clear();
                        self.payload.clear();
                        self.st = St::GfxControl;
                    } else {
                        // non-graphics APC: pass it through verbatim (ESC _ already consumed)
                        self.other.clear();
                        self.other.extend_from_slice(b"\x1b_");
                        self.other.push(b);
                        self.st = if b == 0x1b { St::OtherApcEsc } else { St::OtherApc };
                    }
                }
                St::GfxControl => {
                    if b == b';' { self.st = St::GfxPayload; }
                    else if b == 0x1b { self.st = St::GfxEsc; } // payload-less command (e.g. a=q)
                    else { self.control.push(b); }
                }
                St::GfxPayload => {
                    if b == 0x1b { self.st = St::GfxEsc; } else { self.payload.push(b); }
                }
                St::GfxEsc => {
                    if b == b'\\' {
                        out.commands.push(GraphicsCmd::parse(&self.control, std::mem::take(&mut self.payload)));
                        out.at.push(out.passthrough.len());
                        self.control.clear();
                        self.st = St::Text;
                    } else {
                        // ESC inside payload that wasn't ST — keep it as payload
                        self.payload.push(0x1b);
                        if b == 0x1b { self.st = St::GfxEsc; } else { self.payload.push(b); self.st = St::GfxPayload; }
                    }
                }
                St::OtherApc => {
                    self.other.push(b);
                    if b == 0x1b { self.st = St::OtherApcEsc; }
                }
                St::OtherApcEsc => {
                    self.other.push(b);
                    if b == b'\\' {
                        out.passthrough.append(&mut self.other);
                        self.st = St::Text;
                    } else if b != 0x1b {
                        self.st = St::OtherApc;
                    }
                }
                St::Dcs => {
                    if b == 0x1b { self.st = St::DcsEsc; } else if self.dcs.len() <= MAX_DCS { self.dcs.push(b); }
                }
                St::DcsEsc => {
                    if b == b'\\' {
                        let body = std::mem::take(&mut self.dcs);
                        if body.len() > MAX_DCS {
                            // dropped: too large to be a sane image or string
                        } else if is_sixel(&body) {
                            out.commands.push(GraphicsCmd { control: Vec::new(), payload: body, sixel: true });
                            out.at.push(out.passthrough.len());
                        } else {
                            out.passthrough.extend_from_slice(b"\x1bP");
                            out.passthrough.extend_from_slice(&body);
                            out.passthrough.extend_from_slice(b"\x1b\\");
                        }
                        self.st = St::Text;
                    } else {
                        self.dcs.push(0x1b);
                        if b == 0x1b { self.st = St::DcsEsc; } else { self.dcs.push(b); self.st = St::Dcs; }
                    }
                }
            }
        }
    }
}

use std::collections::HashMap;

/// Parse exactly one APC command from `bytes` (test/helper convenience).
pub fn parse_one(bytes: &[u8]) -> GraphicsCmd {
    let mut tap = GraphicsTap::new();
    tap.feed(bytes).commands.into_iter().next().unwrap_or_default()
}

struct Pending {
    format: u32,         // 24/32/100
    medium: char,        // d/f/t
    width: u32,
    height: u32,
    zlib: bool,
    // Display intent is declared on the OPENING chunk (`a=T`), but the image can
    // only be placed once transmission completes (the final `m=0` chunk, which
    // carries no action). So we remember the intent + placement from the opener.
    display: bool,
    place_col: u16,
    place_row: u16,
    cols: u16,
    rows: u16,
    stay: bool,          // `C=1`: the cursor stays where it was
    data: Vec<u8>,       // decoded payload: pixels/PNG (direct) or path bytes
    b64: Vec<u8>,        // base64 not yet decoded (a chunk split mid-quad)
    bad: bool,           // a chunk failed to decode; drop the image
}

impl Pending {
    /// Decode one chunk's base64. Senders differ: chafa pads every chunk
    /// separately (`=` mid-stream), kitty's spec splits one stream at multiples
    /// of 4. Decoding each complete quad run as it arrives handles both; a
    /// partial quad waits for the next chunk.
    fn push_b64(&mut self, chunk: &[u8]) {
        use base64::Engine;
        // NUL too: mpv's --vo=kitty ends each picture's last chunk with the C
        // string's terminator, which kitty and VTium skip.
        self.b64.extend(chunk.iter().filter(|b| !b.is_ascii_whitespace() && **b != 0));
        let n = if self.b64.last() == Some(&b'=') { self.b64.len() } else { self.b64.len() / 4 * 4 };
        if n == 0 { return; }
        // Lenient: chafa 1.14.0 pads each 512-byte chunk and leaves stray bits
        // in its last character, which kitty accepts and a strict decoder rejects.
        const LENIENT: base64::engine::GeneralPurpose = base64::engine::GeneralPurpose::new(
            &base64::alphabet::STANDARD,
            base64::engine::GeneralPurposeConfig::new()
                .with_decode_allow_trailing_bits(true)
                .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
        );
        match LENIENT.decode(&self.b64[..n]) {
            Ok(v) => self.data.extend_from_slice(&v),
            Err(_) => self.bad = true,
        }
        self.b64.drain(..n);
    }
}

/// A placed image on the app's grid (cell coordinates relative to the app PTY).
/// Stored placements on the normal screen are anchored to their text rows (see
/// `ptyhost`); a resolved one shows image rows `src_row ..src_row + rows` of
/// `full_rows` (0 = the whole image, no crop).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Placement {
    pub image_id: u32,
    pub col: u16,
    pub row: u16,
    pub cols: u16,
    pub rows: u16,
    /// Serial of this placement, the key of its row anchors (0: not anchored,
    /// shown at its fixed rows).
    #[serde(default)]
    pub pid: u32,
    /// Placed on the alternate screen: fixed rows, shown only there.
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub src_row: u16,
    #[serde(default)]
    pub full_rows: u16,
    /// Version of the image's pixels: an app that sends new pixels under the
    /// same id (video, a page that finished loading) gets a new version, so
    /// the apphost sends them on and the frontend loads them again.
    #[serde(default)]
    pub version: u64,
}

/// Where the cursor goes after an image is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorMove {
    /// `C=1`: it stays.
    Stay,
    /// Kitty: the cell after the image's last column on its last row.
    PastImage,
    /// Sixel: down this many rows from the image's top, to the text row
    /// holding the bottom of the sixel cursor's final band (the last image
    /// row, or the row below after a trailing `-`), in the column the image
    /// started. chafa 1.14.5 ends with a newline, 1.14.0 with `-` and none.
    SixelDown(u16),
}

/// An image that [`GraphicsState::apply`] placed: the caller moves the
/// emulator cursor and anchors the placement to the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub pid: u32,
    pub cols: u16,
    pub rows: u16,
    pub cursor: CursorMove,
}

/// Image ids from here up are synthesized for sixel images (apps pick small ids).
const SIXEL_BASE: u32 = 0xF000_0000;
/// Placements kept per app; the oldest go first.
const MAX_PLACEMENTS: usize = 64;
/// Default cell size the hosted PTY reports and image footprints assume, until
/// the frontend tells the real one ([`set_cell`]).
pub const CELL_W: u32 = 8;
pub const CELL_H: u32 = 16;

static CELL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(CELL_W << 16 | CELL_H);

/// Cell size in pixels the hosted PTYs report and image footprints use: the
/// real terminal's cell when the frontend sent it, so an app paints pictures
/// at the size they are shown and the terminal does not scale them.
pub fn cell() -> (u32, u32) {
    let v = CELL.load(std::sync::atomic::Ordering::Relaxed);
    (v >> 16, v & 0xffff)
}

/// Set the cell size (ignored when 0); true when it changed.
pub fn set_cell(w: u32, h: u32) -> bool {
    if w == 0 || h == 0 || w > 0xffff || h > 0xffff {
        return false;
    }
    CELL.swap(w << 16 | h, std::sync::atomic::Ordering::Relaxed) != (w << 16 | h)
}

/// Captured graphics state for one hosted app.
pub struct GraphicsState {
    images: HashMap<u32, Vec<u8>>,    // id → PNG
    pending: HashMap<u32, Pending>,
    pub placements: Vec<Placement>,
    pub queries: Vec<Vec<u8>>,        // a=q replies to write back to the PTY
    pub generation: u64,              // bumped on any change (session dirty check)
    next_pid: u32,
    next_sixel: u32,
    /// Version of each image's pixels (see [`Placement::version`]).
    versions: HashMap<u32, u64>,
    next_version: u64,
    /// Image id of the chunked transmission in progress: continuation chunks
    /// may carry only `m=` (the spec needs the id on the first chunk only).
    chunking: Option<u32>,
}

impl Default for GraphicsState {
    fn default() -> Self { Self::new() }
}

impl GraphicsState {
    pub fn new() -> Self {
        Self {
            images: HashMap::new(),
            pending: HashMap::new(),
            placements: Vec::new(),
            queries: Vec::new(),
            generation: 0,
            next_pid: 1,
            next_sixel: SIXEL_BASE,
            chunking: None,
            versions: HashMap::new(),
            next_version: 1,
        }
    }
    pub fn png(&self, id: u32) -> Option<&[u8]> { self.images.get(&id).map(|v| v.as_slice()) }

    /// Insert a decoded PNG under `id` directly (integration tests).
    #[doc(hidden)]
    pub fn insert_image_for_test(&mut self, id: u32, png: Vec<u8>) {
        self.images.insert(id, png);
    }

    /// Push a placement directly (integration tests).
    #[doc(hidden)]
    pub fn push_placement_for_test(&mut self, p: Placement) {
        self.placements.push(p);
    }

    fn num(cmd: &GraphicsCmd, k: char, default: u32) -> u32 {
        cmd.get(k).and_then(|v| v.parse().ok()).unwrap_or(default)
    }

    /// Apply a command at cursor cell `(col,row)`. Returns the placement when
    /// the command displayed an image. The embedded emulator never sees the
    /// image, so the caller moves its cursor as [`Shown::cursor`] says, or text
    /// written after the image would land under it.
    pub fn apply(&mut self, cmd: &GraphicsCmd, col: u16, row: u16) -> Option<Shown> {
        if cmd.sixel {
            return self.sixel(&cmd.payload, col, row);
        }
        let action = cmd.get('a').unwrap_or_else(|| "t".into());
        match action.as_str() {
            "t" | "T" => {
                let id = match (cmd.get('i'), cmd.get('a'), self.chunking) {
                    (None, None, Some(id)) => id,
                    _ => Self::num(cmd, 'i', 0),
                };
                self.accumulate(cmd, id, action == "T", col, row);
                let mut moved = None;
                if cmd.get('m').as_deref() == Some("1") {
                    self.chunking = Some(id);
                } else {
                    self.chunking = None;
                    // Capture the opener's display intent before consuming `pending`.
                    if let Some((display, pc, pr, pcols, prows, stay)) = self.finish_transmit(id) {
                        if display {
                            let cursor = if stay { CursorMove::Stay } else { CursorMove::PastImage };
                            moved = self.place_resolved(id, pc, pr, pcols, prows, cursor);
                        }
                    }
                }
                self.generation += 1;
                moved
            }
            "p" => {
                let id = Self::num(cmd, 'i', 0);
                let moved = self.place(id, col, row, cmd);
                self.generation += 1;
                moved
            }
            "d" => { self.delete(cmd); self.generation += 1; None }
            "q" => { self.queries.push(reply_ok(Self::num(cmd, 'i', 0))); None }
            _ => None,
        }
    }

    /// Append a transmission chunk. The opener (first chunk for this id) sets the
    /// format/medium/dimensions and the display intent + placement; continuation
    /// chunks (`m=1`, no action) only append payload.
    fn accumulate(&mut self, cmd: &GraphicsCmd, id: u32, display: bool, col: u16, row: u16) {
        // An opener (it has `a=`) starts over: an unfinished earlier
        // transmission of this id would otherwise swallow it.
        if cmd.get('a').is_some() {
            self.pending.remove(&id);
        }
        let e = self.pending.entry(id).or_insert_with(|| Pending {
            format: Self::num(cmd, 'f', 32),
            medium: cmd.get('t').and_then(|s| s.chars().next()).unwrap_or('d'),
            width: Self::num(cmd, 's', 0),
            height: Self::num(cmd, 'v', 0),
            zlib: cmd.get('o').as_deref() == Some("z"),
            display,
            place_col: col,
            place_row: row,
            cols: Self::num(cmd, 'c', 0) as u16,
            rows: Self::num(cmd, 'r', 0) as u16,
            stay: cmd.get('C').as_deref() == Some("1"),
            data: Vec::new(),
            b64: Vec::new(),
            bad: false,
        });
        e.push_b64(&cmd.payload);
    }

    /// Finish a transmission: decode + store the image. Returns the opener's
    /// `(display, place_col, place_row, cols, rows, stay)` so the caller can place it.
    fn finish_transmit(&mut self, id: u32) -> Option<(bool, u16, u16, u16, u16, bool)> {
        let p = self.pending.remove(&id)?;
        let intent = (p.display, p.place_col, p.place_row, p.cols, p.rows, p.stay);
        if let Some(png) = crate::imgstats::time("app decode+png", || decode(&p), |r| r.as_ref().map_or(0, |v| v.len())) {
            self.images.insert(id, png);
            let v = self.next_version;
            self.next_version += 1;
            self.versions.insert(id, v);
            for pl in self.placements.iter_mut().filter(|pl| pl.image_id == id) {
                pl.version = v;
            }
        }
        Some(intent)
    }

    fn place(&mut self, id: u32, col: u16, row: u16, cmd: &GraphicsCmd) -> Option<Shown> {
        let cols = Self::num(cmd, 'c', 0) as u16;
        let rows = Self::num(cmd, 'r', 0) as u16;
        let cursor = if cmd.get('C').as_deref() == Some("1") { CursorMove::Stay } else { CursorMove::PastImage };
        self.place_resolved(id, col, row, cols, rows, cursor)
    }

    /// Decode a sixel DCS body, store it under a fresh id and place it at the cursor.
    fn sixel(&mut self, body: &[u8], col: u16, row: u16) -> Option<Shown> {
        let (rgba, w, h, end_y) = decode_sixel(body)?;
        let png = reencode_raw(&rgba, w, h, true)?;
        let id = self.next_sixel;
        self.next_sixel = self.next_sixel.checked_add(1).unwrap_or(SIXEL_BASE);
        self.images.insert(id, png);
        let (cell_w, cell_h) = cell();
        let cols = w.div_ceil(cell_w).clamp(1, u16::MAX as u32) as u16;
        let rows = h.div_ceil(cell_h).clamp(1, u16::MAX as u32) as u16;
        self.generation += 1;
        // the text row holding the bottom pixel of the band the sixel cursor ends on
        let down = ((end_y + 5) / cell().1).min(u16::MAX as u32) as u16;
        self.place_resolved(id, col, row, cols, rows, CursorMove::SixelDown(down))
    }

    /// Mark placement `pid` as made on the alternate screen (fixed rows).
    pub fn set_alt(&mut self, pid: u32) {
        if let Some(p) = self.placements.iter_mut().find(|p| p.pid == pid) { p.alt = true; }
    }

    /// Drop a placement's image when it is a sixel image (nothing else can place it).
    fn forget(&mut self, p: &Placement) {
        if p.image_id >= SIXEL_BASE { self.images.remove(&p.image_id); }
    }

    /// Place image `id` at `(col,row)` spanning `cols×rows` cells (deriving the
    /// footprint from the pixel size when `cols`/`rows` are unspecified).
    /// Returns the footprint, or `None` when the image is unknown.
    fn place_resolved(&mut self, id: u32, col: u16, row: u16, cols: u16, rows: u16, cursor: CursorMove) -> Option<Shown> {
        if !self.images.contains_key(&id) {
            return None;
        }
        let (cols, rows) = if cols > 0 && rows > 0 {
            (cols, rows)
        } else {
            derive_cells(self.images.get(&id))
        };
        self.placements.retain(|pl| pl.image_id != id); // one placement per id (spike)
        let pid = self.next_pid;
        self.next_pid = self.next_pid.wrapping_add(1).max(1);
        let version = self.versions.get(&id).copied().unwrap_or(0);
        self.placements.push(Placement { image_id: id, col, row, cols, rows, pid, version, ..Default::default() });
        while self.placements.len() > MAX_PLACEMENTS {
            let old = self.placements.remove(0);
            self.forget(&old);
        }
        Some(Shown { pid, cols, rows, cursor })
    }

    fn delete(&mut self, cmd: &GraphicsCmd) {
        match cmd.get('d').as_deref() {
            Some("i") | Some("I") => {
                let id = Self::num(cmd, 'i', 0);
                self.placements.retain(|p| p.image_id != id);
            }
            _ => {
                // a/A or unspecified → all
                for p in std::mem::take(&mut self.placements) { self.forget(&p); }
            }
        }
    }
}

/// `ESC _ G i=<id>;OK ESC \`
fn reply_ok(id: u32) -> Vec<u8> {
    format!("\x1b_Gi={id};OK\x1b\\").into_bytes()
}

/// Decode a completed transmission into PNG bytes.
fn decode(p: &Pending) -> Option<Vec<u8>> {
    // `data` is the decoded payload: the image itself (direct) or a path.
    if p.bad || !p.b64.is_empty() { return None; }
    let decoded = p.data.clone();
    let raw: Vec<u8> = match p.medium {
        // File/temp-file transmission carries a path. PTY output can be
        // attacker-controlled (e.g. `cat`ing an untrusted file that embeds a
        // crafted graphics escape), and the decoded image is transmitted to the
        // attached client — so an unrestricted read would be an arbitrary
        // file-read / exfiltration vector. Sandbox it to temp dirs where graphics
        // apps legitimately stage images.
        'f' | 't' => read_sandboxed(&String::from_utf8_lossy(&decoded))?,
        _ => decoded, // 'd'
    };
    let raw = if p.zlib { inflate(&raw)? } else { raw };
    match p.format {
        100 => { image::load_from_memory(&raw).ok()?; Some(raw) } // already PNG; validate
        24 => reencode_raw(&raw, p.width, p.height, false),
        32 => reencode_raw(&raw, p.width, p.height, true),
        _ => image::load_from_memory(&raw).ok().map(|_| raw),
    }
}

/// Read a file referenced by a Kitty `t=f`/`t=t` transmission, sandboxed against
/// arbitrary-file-read via crafted PTY escapes. Only regular files under a temp
/// directory are allowed; the path is canonicalized first (defeating symlink and
/// `..` traversal escapes), and the read is size-capped against device/huge files.
fn read_sandboxed(path_str: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    const MAX_BYTES: u64 = 64 * 1024 * 1024;
    let canon = std::fs::canonicalize(path_str).ok()?;
    // Allowed roots: the platform temp dir ($TMPDIR) and /tmp (canonicalized, so
    // macOS's /tmp -> /private/tmp resolves correctly).
    let roots = [std::env::temp_dir(), std::path::PathBuf::from("/tmp")];
    let allowed = roots
        .iter()
        .filter_map(|r| std::fs::canonicalize(r).ok())
        .any(|root| canon.starts_with(&root));
    if !allowed {
        return None;
    }
    let meta = std::fs::metadata(&canon).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let mut buf = Vec::new();
    std::fs::File::open(&canon).ok()?.take(MAX_BYTES).read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(data).read_to_end(&mut out).ok()?;
    Some(out)
}

fn reencode_raw(raw: &[u8], w: u32, h: u32, alpha: bool) -> Option<Vec<u8>> {
    if w == 0 || h == 0 { return None; }
    // Exactly w x h pixels: the encoder panics on a longer buffer.
    let need = (w as usize).checked_mul(h as usize)?.checked_mul(if alpha { 4 } else { 3 })?;
    let raw = raw.get(..need)?.to_vec();
    let img = if alpha {
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(w, h, raw)?)
    } else {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_raw(w, h, raw)?)
    };
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

/// Approximate a cell footprint from the image pixel size (8x16 px cells).
fn derive_cells(png: Option<&Vec<u8>>) -> (u16, u16) {
    use image::GenericImageView;
    if let Some(bytes) = png {
        if let Ok(img) = image::load_from_memory(bytes) {
            let (w, h) = img.dimensions();
            return (((w / cell().0).max(1)) as u16, ((h / cell().1).max(1)) as u16);
        }
    }
    (10, 5)
}

/// Largest sixel canvas side in pixels.
const SIXEL_MAX: usize = 4096;

/// The VT340 default palette (percent RGB), registers 0 to 15.
const SIXEL_VT340: [[u32; 3]; 16] = [
    [0, 0, 0], [20, 20, 80], [80, 13, 13], [20, 80, 20], [80, 20, 80], [20, 80, 80], [80, 80, 20], [53, 53, 53],
    [26, 26, 26], [33, 33, 60], [60, 26, 26], [33, 60, 33], [60, 33, 60], [33, 60, 60], [60, 60, 33], [80, 80, 80],
];

fn pct(v: u32) -> u8 { ((v.min(100) * 255 + 50) / 100) as u8 }

/// DEC HLS (hue 0 = blue, 120 = red, 240 = green; lightness and saturation in percent) to RGB.
fn hls(h: u32, l: u32, s: u32) -> [u8; 3] {
    let h = ((h % 360 + 240) % 360) as f32;
    let (l, s) = (l.min(100) as f32 / 100.0, s.min(100) as f32 / 100.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let m = l - c / 2.0;
    let f = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [f(r), f(g), f(b)]
}

/// One pass over sixel data: calls `paint(x, y, rgb)` for every set pixel and
/// returns `(width, height, end_y)`: the painted extent or the raster size, the
/// larger, and the top of the band the sixel cursor ends on.
fn sixel_pass(data: &[u8], mut paint: impl FnMut(usize, usize, [u8; 3])) -> (usize, usize, usize) {
    let mut pal = [[0u8; 3]; 256];
    for (i, c) in SIXEL_VT340.iter().enumerate() { pal[i] = [pct(c[0]), pct(c[1]), pct(c[2])]; }
    let (mut x, mut y, mut color) = (0usize, 0usize, 0usize);
    let (mut w, mut h, mut rw, mut rh) = (0usize, 0usize, 0usize, 0usize);
    let params = |i: &mut usize| -> Vec<u32> {
        let (mut v, mut cur) = (Vec::new(), None::<u32>);
        while let Some(&b) = data.get(*i) {
            match b {
                b'0'..=b'9' => cur = Some(cur.unwrap_or(0).saturating_mul(10).saturating_add((b - b'0') as u32)),
                b';' => v.push(cur.take().unwrap_or(0)),
                _ => break,
            }
            *i += 1;
        }
        v.extend(cur);
        v
    };
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        i += 1;
        let (bits, n) = match b {
            b'"' => {
                let p = params(&mut i);
                if p.len() >= 4 { (rw, rh) = (p[2] as usize, p[3] as usize); }
                continue;
            }
            b'#' => {
                let p = params(&mut i);
                color = p.first().copied().unwrap_or(0) as usize % 256;
                if p.len() >= 5 {
                    pal[color] = if p[1] == 1 { hls(p[2], p[3], p[4]) } else { [pct(p[2]), pct(p[3]), pct(p[4])] };
                }
                continue;
            }
            b'!' => {
                let n = params(&mut i).first().copied().unwrap_or(1).max(1) as usize;
                match data.get(i) {
                    Some(&s @ 63..=126) => { i += 1; (s - 63, n) }
                    _ => continue,
                }
            }
            b'$' => { x = 0; continue; }
            b'-' => { x = 0; y += 6; continue; }
            63..=126 => (b - 63, 1),
            _ => continue,
        };
        let n = n.min(SIXEL_MAX.saturating_sub(x));
        if bits != 0 {
            for dy in 0..6 {
                if bits >> dy & 1 == 1 && y + dy < SIXEL_MAX {
                    for dx in 0..n { paint(x + dx, y + dy, pal[color]); }
                    h = h.max(y + dy + 1);
                }
            }
        }
        x += n;
        w = w.max(x);
    }
    (w.max(rw).min(SIXEL_MAX), h.max(rh).min(SIXEL_MAX), y)
}

/// Decode a sixel DCS body (`P1;P2;P3 q data`, without `ESC P` and ST) to
/// RGBA `(pixels, width, height, end_y)`, `end_y` being the top of the band
/// the sixel cursor ends on. Pixels no sixel sets stay transparent, so the
/// pane background shows (what P2 = 0 asks for as well).
pub fn decode_sixel(body: &[u8]) -> Option<(Vec<u8>, u32, u32, u32)> {
    let data = &body[body.iter().position(|&b| b == b'q')? + 1..];
    let (w, h, end_y) = sixel_pass(data, |_, _, _| {});
    if w == 0 || h == 0 { return None; }
    let mut buf = vec![0u8; w * h * 4];
    sixel_pass(data, |x, y, c| {
        if x < w && y < h {
            let o = (y * w + x) * 4;
            buf[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    });
    Some((buf, w as u32, h as u32, end_y.min(SIXEL_MAX) as u32))
}
