use tetron_wm::kittygfx::{decode_sixel, CursorMove, GraphicsTap};

/// Build a Kitty graphics APC: ESC _ G <control> ; <payload> ESC \
fn apc(control: &str, payload: &str) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"\x1b_G");
    v.extend_from_slice(control.as_bytes());
    v.push(b';');
    v.extend_from_slice(payload.as_bytes());
    v.extend_from_slice(b"\x1b\\");
    v
}

#[test]
fn splits_graphics_from_text() {
    let mut tap = GraphicsTap::new();
    let mut input = b"hello".to_vec();
    input.extend(apc("a=T,f=100,i=1", "AAAA"));
    input.extend_from_slice(b"world");
    let out = tap.feed(&input);
    assert_eq!(out.passthrough, b"helloworld");
    assert_eq!(out.commands.len(), 1);
    let c = &out.commands[0];
    assert_eq!(c.get('a').as_deref(), Some("T"));
    assert_eq!(c.get('i').as_deref(), Some("1"));
    assert_eq!(c.payload, b"AAAA");
}

#[test]
fn records_where_each_command_sat_in_the_text() {
    let mut tap = GraphicsTap::new();
    let mut input = b"ab".to_vec();
    input.extend(apc("a=p,i=1", ""));
    input.extend_from_slice(b"cde");
    input.extend(apc("a=p,i=2", ""));
    input.extend_from_slice(b"f");
    let out = tap.feed(&input);
    assert_eq!(out.passthrough, b"abcdef");
    assert_eq!(out.at, vec![2, 5]);
}

#[test]
fn reassembles_apc_split_across_feeds() {
    let mut tap = GraphicsTap::new();
    let full = apc("a=t,i=9", "XYZ");
    let (a, b) = full.split_at(5); // split mid-APC
    let o1 = tap.feed(a);
    assert!(o1.commands.is_empty());
    assert!(o1.passthrough.is_empty()); // APC bytes are withheld, not passed through
    let o2 = tap.feed(b);
    assert_eq!(o2.commands.len(), 1);
    assert_eq!(o2.commands[0].get('i').as_deref(), Some("9"));
}

#[test]
fn non_graphics_apc_passes_through() {
    let mut tap = GraphicsTap::new();
    // ESC _ X ... ESC \  (not a 'G' graphics APC)
    let input = b"\x1b_Xsomething\x1b\\rest".to_vec();
    let out = tap.feed(&input);
    assert!(out.commands.is_empty());
    assert_eq!(out.passthrough, input); // passed through untouched
}

#[test]
fn transparency_invariant_for_non_graphics() {
    // For any input WITHOUT a graphics APC, passthrough == input exactly and
    // commands is empty. Covers plain text, CSI (ESC [ … m), OSC (ESC ] … BEL/ST),
    // and non-sixel DCS (ESC P … ST): none are graphics, so all pass through untouched.
    let cases: &[&[u8]] = &[
        b"plain text\nwith newlines\t and tabs",
        b"\x1b[0m\x1b[1;31mcolored\x1b[m",          // CSI SGR sequences
        b"\x1b]0;window title\x07rest",              // OSC terminated by BEL
        b"\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\", // OSC terminated by ST
        b"\x1bP$qm\x1b\\",                            // DCS that is not sixel (DECRQSS)
        b"\x1b_Xnon-graphics apc\x1b\\tail",         // non-graphics APC
    ];
    for case in cases {
        let mut tap = GraphicsTap::new();
        let out = tap.feed(case);
        assert!(out.commands.is_empty(), "unexpected command for {case:?}");
        assert_eq!(out.passthrough, *case, "passthrough corrupted for {case:?}");
    }
}

use tetron_wm::kittygfx::GraphicsState;

fn tiny_png() -> Vec<u8> {
    // 1x1 red PNG, generated via the image crate.
    let img = image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

#[test]
fn direct_png_transmit_decodes() {
    use base64::Engine;
    let png = tiny_png();
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    let cmd = tetron_wm::kittygfx::parse_one(&apc("a=t,f=100,t=d,i=7", &b64));
    let mut st = GraphicsState::new();
    st.apply(&cmd, 0, 0);
    assert!(st.png(7).is_some());
    assert!(image::load_from_memory(st.png(7).unwrap()).is_ok());
}

#[test]
fn raw_rgba_transmit_decodes() {
    use base64::Engine;
    // 2x2 RGBA = 16 bytes
    let raw: Vec<u8> = (0..16).map(|i| i as u8).collect();
    let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
    let cmd = tetron_wm::kittygfx::parse_one(&apc("a=t,f=32,t=d,s=2,v=2,i=3", &b64));
    let mut st = GraphicsState::new();
    st.apply(&cmd, 0, 0);
    assert!(st.png(3).is_some());
}

#[test]
fn chunked_transmit_reassembles() {
    use base64::Engine;
    let png = tiny_png();
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    let (a, b) = b64.split_at(b64.len() / 2);
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=t,f=100,t=d,i=5,m=1", a)), 0, 0);
    assert!(st.png(5).is_none()); // not complete yet
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("i=5,m=0", b)), 0, 0);
    assert!(st.png(5).is_some());
}

#[test]
fn transmit_and_display_places_at_cursor() {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(tiny_png());
    let cmd = tetron_wm::kittygfx::parse_one(&apc("a=T,f=100,t=d,i=2,c=4,r=2", &b64));
    let mut st = GraphicsState::new();
    st.apply(&cmd, 6, 3);
    assert_eq!(st.placements.len(), 1);
    let p = &st.placements[0];
    assert_eq!((p.col, p.row, p.cols, p.rows), (6, 3, 4, 2));
}

#[test]
fn delete_all_and_by_id() {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(tiny_png());
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=100,t=d,i=1,c=1,r=1", &b64)), 0, 0);
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=100,t=d,i=2,c=1,r=1", &b64)), 1, 0);
    assert_eq!(st.placements.len(), 2);
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=d,d=i,i=1", "")), 0, 0);
    assert_eq!(st.placements.len(), 1);
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=d,d=A", "")), 0, 0);
    assert!(st.placements.is_empty());
}

#[test]
fn query_pushes_ok_reply() {
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=q,i=99", "")), 0, 0);
    assert_eq!(st.queries.len(), 1);
    assert!(st.queries[0].windows(2).any(|w| w == b"OK"));
}

#[test]
fn file_source_outside_temp_is_refused() {
    use base64::Engine;
    // A real, readable file OUTSIDE any temp dir must be rejected (no arbitrary read
    // via a crafted t=f escape in untrusted PTY output).
    let secret = "/etc/hosts"; // exists on macOS/Linux, not under a temp dir
    assert!(std::path::Path::new(secret).exists());
    let path_b64 = base64::engine::general_purpose::STANDARD.encode(secret.as_bytes());
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=t,f=100,t=f,i=4", &path_b64)), 0, 0);
    assert!(st.png(4).is_none(), "reads outside temp dirs must be refused");
}

#[test]
fn temp_file_source_is_read() {
    use base64::Engine;
    let dir = std::env::temp_dir().join(format!("tetron-wm-a2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("img.png");
    std::fs::write(&path, tiny_png()).unwrap();
    let path_b64 = base64::engine::general_purpose::STANDARD.encode(path.to_string_lossy().as_bytes());
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=t,f=100,t=t,i=8", &path_b64)), 0, 0);
    assert!(st.png(8).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn chunked_transmit_and_display_places_after_completion() {
    // Mirrors chafa/real emitters: a=T + dims + c/r live on the OPENING chunk
    // (m=1); continuation/final chunks carry only m=. The image must be PLACED when
    // transmission completes, even though the final chunk has no a=T. (Regression:
    // previously the image decoded but was never placed → nothing rendered.)
    use base64::Engine;
    let raw: Vec<u8> = (0..16).map(|i| i as u8).collect(); // 2x2 RGBA
    let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
    let (h1, h2) = b64.split_at(b64.len() / 2);
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=32,s=2,v=2,c=4,r=2,m=1", h1)), 6, 3);
    assert!(st.placements.is_empty(), "must not place until transmission completes");
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("m=0", h2)), 9, 9);
    assert_eq!(st.placements.len(), 1, "placed on completion");
    let p = &st.placements[0];
    // Placement uses the OPENER's cursor (6,3) + c/r (4,2), not the final chunk's cursor.
    assert_eq!((p.col, p.row, p.cols, p.rows), (6, 3, 4, 2));
    assert!(st.png(0).is_some());
}

type Cmds = Vec<(Vec<(char, String)>, Vec<u8>)>;

/// Feed `stream` in chunks cut at `cuts`, collecting all passthrough bytes and
/// commands (as control + payload) across the feeds.
fn feed_chunked(stream: &[u8], cuts: &[usize]) -> (Vec<u8>, Cmds) {
    let mut tap = GraphicsTap::new();
    let (mut pass, mut cmds) = (Vec::new(), Vec::new());
    let mut out = tetron_wm::kittygfx::Split::default();
    let mut at = 0;
    for &c in cuts.iter().chain(std::iter::once(&stream.len())) {
        let chunk = &stream[at..c];
        if tap.passes_through(chunk) {
            // The reader's zero-copy path must agree with feed.
            let mut probe = GraphicsTap::new();
            let o = probe.feed(chunk);
            assert_eq!(o.passthrough, chunk, "passes_through lied for {chunk:?}");
            assert!(o.commands.is_empty());
        }
        tap.feed_into(chunk, &mut out);
        pass.extend_from_slice(&out.passthrough);
        cmds.extend(out.commands.drain(..).map(|c| (c.control, c.payload)));
        at = c;
    }
    (pass, cmds)
}

/// The bulk-scanning tap gives the same result however the stream is split
/// across reads: whole, at every single cut point, and one byte at a time
/// (one byte per feed exercises only the per-byte state machine).
#[test]
fn split_escapes_across_reads_match_whole_feed() {
    let mut streams: Vec<Vec<u8>> = vec![
        b"hello\x1b[31mred\x1b[0m".to_vec(),
        [b"a".as_slice(), &apc("a=T,f=100,i=1", "AAAA"), b"b\x1b_Xother\x1b\\c"].concat(),
        b"\x1b\x1b_Gi=2,a=q\x1b\\\x1b\x1bx".to_vec(),
        b"\x1b_Gm=1;pay\x1bload\x1b\x1b\\tail\x1b".to_vec(),
        b"\x1b_X\x1b\x1bdata\x1b\\\x1b]0;t\x07".to_vec(),
    ];
    // Pseudo-random streams over the bytes that drive the state machine.
    let alphabet = b"\x1b_G;\\Xa=1,t";
    let mut seed: u32 = 12345;
    for _ in 0..200 {
        let len = 1 + (seed % 40) as usize;
        let mut s = Vec::with_capacity(len);
        for _ in 0..len {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            s.push(alphabet[(seed >> 16) as usize % alphabet.len()]);
        }
        streams.push(s);
    }
    for s in &streams {
        let whole = feed_chunked(s, &[]);
        for cut in 0..=s.len() {
            assert_eq!(feed_chunked(s, &[cut]), whole, "cut at {cut} of {s:?}");
        }
        let bytes: Vec<usize> = (1..s.len()).collect();
        assert_eq!(feed_chunked(s, &bytes), whole, "byte at a time {s:?}");
    }
}

#[test]
fn passes_through_only_in_plain_text_state() {
    let mut tap = GraphicsTap::new();
    assert!(tap.passes_through(b"plain \x1b[1mbold\x1b[m"));
    assert!(!tap.passes_through(b"x\x1b_Gi=1\x1b\\"));
    assert!(!tap.passes_through(b"ends with esc\x1b"));
    tap.feed(b"\x1b_Gi=1;partial");
    assert!(!tap.passes_through(b"plain"), "mid-APC bytes are not text");
}

/// chafa's form: a payload-less `a=T` opener, every chunk base64-padded on its
/// own (so `=` appears mid-stream), then a bare `m=0` closer.
#[test]
fn chafa_style_per_chunk_padding_displays() {
    use base64::Engine;
    let raw: Vec<u8> = (0..36).map(|i| i as u8).collect(); // 3x3 RGBA
    let mut stream = b"\x1b_Ga=T,f=32,s=3,v=3,c=3,r=2,m=1\x1b\\".to_vec();
    for part in raw.chunks(5) {
        let b64 = base64::engine::general_purpose::STANDARD.encode(part);
        assert!(b64.ends_with('='), "test needs padded chunks");
        stream.extend(apc("m=1", &b64));
    }
    stream.extend_from_slice(b"\x1b_Gm=0\x1b\\");
    let mut tap = GraphicsTap::new();
    let mut st = GraphicsState::new();
    for c in tap.feed(&stream).commands { st.apply(&c, 4, 1); }
    assert!(st.png(0).is_some());
    assert_eq!(st.placements.len(), 1);
    let p = &st.placements[0];
    assert_eq!((p.col, p.row, p.cols, p.rows), (4, 1, 3, 2));
}

/// Corrupt base64 in any chunk drops the image instead of placing garbage.
#[test]
fn bad_base64_chunk_drops_image() {
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=32,s=1,v=1,i=9,m=1", "AAAA")), 0, 0);
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("i=9,m=0", "@@@@")), 0, 0);
    assert!(st.png(9).is_none());
    assert!(st.placements.is_empty());
}

/// A displayed image reports its footprint so the host can move the cursor;
/// `C=1` (cursor stays) and transmit-only report nothing.
#[test]
fn display_reports_cursor_move_unless_c1() {
    let png = tiny_png();
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    let mut st = GraphicsState::new();
    let one = |st: &mut GraphicsState, c: &str| {
        st.apply(&tetron_wm::kittygfx::parse_one(&apc(c, &b64)), 0, 0).map(|s| (s.cols, s.rows, s.cursor))
    };
    assert_eq!(one(&mut st, "a=T,f=100,i=1,c=5,r=2"), Some((5, 2, CursorMove::PastImage)));
    assert_eq!(one(&mut st, "a=T,f=100,i=2,c=5,r=2,C=1"), Some((5, 2, CursorMove::Stay)));
    assert_eq!(one(&mut st, "a=t,f=100,i=3"), None);
    let put = |st: &mut GraphicsState, c: &str| {
        st.apply(&tetron_wm::kittygfx::parse_one(format!("\x1b_G{c}\x1b\\").as_bytes()), 0, 0).map(|s| (s.cols, s.rows, s.cursor))
    };
    assert_eq!(put(&mut st, "a=p,i=3,c=2,r=1"), Some((2, 1, CursorMove::PastImage)));
    assert_eq!(put(&mut st, "a=p,i=3,c=2,r=1,C=1"), Some((2, 1, CursorMove::Stay)));
}

/// A sixel DCS is taken out of the text and decoded; other DCS strings
/// (DECRQSS `$q`) pass through to the emulator unchanged.
#[test]
fn tap_captures_sixel_and_passes_other_dcs() {
    let mut tap = GraphicsTap::new();
    let split = tap.feed(b"ab\x1bPq#0;2;100;0;0~~\x1b\\cd\x1bP$qm\x1b\\e");
    assert_eq!(split.commands.len(), 1);
    assert!(split.commands[0].sixel);
    assert_eq!(split.at, vec![2]);
    assert_eq!(split.passthrough, b"abcd\x1bP$qm\x1b\\e");
    // split across reads
    let mut tap = GraphicsTap::new();
    let mut n = 0;
    for chunk in [&b"x\x1bP0;1"[..], b";0q\"1;1;2;6#1~", b"~\x1b", b"\\y"] {
        n += tap.feed(chunk).commands.len();
    }
    assert_eq!(n, 1);
    assert!(!tap.passes_through(b"\x1bPq"));
}

/// Colours (RGB percent and DEC HLS), repeats, `$` and `-` bands and the
/// raster size decode to the expected pixels.
#[test]
fn sixel_decodes_colours_repeats_and_bands() {
    // red 2 px wide full band, then a band below with HLS green (hue 240) one pixel tall
    let (px, w, h, _) = decode_sixel(b"q\"1;1;3;8#1;2;100;0;0!2~$#2;1;240;50;100?-@").unwrap();
    assert_eq!((w, h), (3, 8));
    let at = |x: u32, y: u32| { let o = ((y * w + x) * 4) as usize; [px[o], px[o + 1], px[o + 2], px[o + 3]] };
    assert_eq!(at(0, 0), [255, 0, 0, 255]);
    assert_eq!(at(1, 5), [255, 0, 0, 255]);
    assert_eq!(at(2, 0)[3], 0, "unset pixels stay transparent");
    assert_eq!(at(0, 6), [0, 255, 0, 255]);
    assert_eq!(at(0, 7)[3], 0);
    assert!(decode_sixel(b"q").is_none());
}

/// A sixel image is placed at the cursor with its pixel size in 8x16 cells,
/// and the cursor ends on the text row of the final sixel band (xterm).
#[test]
fn sixel_places_at_cursor_and_moves_below() {
    let mut st = GraphicsState::new();
    // 20 x 30 px: 3 x 2 cells
    let mut body = b"q\"1;1;20;30#1;2;0;0;100".to_vec();
    for band in 0..5 { if band > 0 { body.push(b'-'); } body.extend_from_slice(b"!20~"); }
    let mut tap = GraphicsTap::new();
    let mut stream = b"\x1bP".to_vec();
    stream.extend_from_slice(&body);
    stream.extend_from_slice(b"\x1b\\");
    let cmd = tap.feed(&stream).commands.remove(0);
    let shown = st.apply(&cmd, 4, 1).unwrap();
    // bands at 0..24: the cursor ends on band 24, text row 1 (the last image row)
    assert_eq!((shown.cols, shown.rows, shown.cursor), (3, 2, CursorMove::SixelDown(1)));
    let p = &st.placements[0];
    assert_eq!((p.col, p.row, p.cols, p.rows), (4, 1, 3, 2));
    assert!(st.png(p.image_id).is_some());
    // deleting all placements frees the sixel image
    let id = p.image_id;
    st.apply(&tetron_wm::kittygfx::parse_one(b"\x1b_Ga=d\x1b\\"), 0, 0);
    assert!(st.png(id).is_none());
}

/// A trailing `-` (chafa 1.14.0 ends with one and no newline) moves the text
/// cursor to the row below a 30 px image; without it the cursor stays on its last row.
#[test]
fn sixel_trailing_graphics_newline_moves_text_cursor_below() {
    let body = |tail: &str| {
        let mut b = b"q\"1;1;8;30#1;2;0;0;100~".to_vec();
        for _ in 0..4 { b.extend_from_slice(b"-~"); }
        b.extend_from_slice(tail.as_bytes());
        b
    };
    assert_eq!(decode_sixel(&body("")).unwrap().3, 24);
    assert_eq!(decode_sixel(&body("-")).unwrap().3, 30);
    let mut st = GraphicsState::new();
    let cmd = |b: Vec<u8>| tetron_wm::kittygfx::GraphicsCmd { control: vec![], payload: b, sixel: true };
    assert_eq!(st.apply(&cmd(body("")), 0, 0).unwrap().cursor, CursorMove::SixelDown(1));
    assert_eq!(st.apply(&cmd(body("-")), 0, 0).unwrap().cursor, CursorMove::SixelDown(2));
}

/// chafa 1.14.0 pads every 512-byte chunk and leaves stray bits in the last
/// base64 character; the image must still decode.
#[test]
fn chunk_padding_with_stray_bits_decodes() {
    use base64::Engine;
    let raw = [7u8; 2 * 2 * 4];
    let mut a = base64::engine::general_purpose::STANDARD.encode(&raw[..8]).into_bytes();
    // 8 bytes -> "BwcHBwcHBwc=": 'c' to 'd' sets a stray low bit before the '='
    let k = a.len() - 2;
    assert_eq!(a[k], b'c');
    a[k] = b'd';
    let b = base64::engine::general_purpose::STANDARD.encode(&raw[8..]);
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=32,s=2,v=2,i=3,c=1,r=1,m=1", std::str::from_utf8(&a).unwrap())), 0, 0);
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("i=3,m=0", &b)), 0, 0);
    assert!(st.png(3).is_some(), "image decoded despite stray bits");
}

#[test]
fn chunked_transmit_with_an_id_only_on_the_opener() {
    // kitty's spec and tetron-ladybird: `i=` on the first chunk, continuation
    // chunks carry only `m=`. They belong to the opener's id, not id 0.
    use base64::Engine;
    let raw: Vec<u8> = (0..16).map(|i| i as u8).collect(); // 2x2 RGBA
    let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
    let (h1, h2) = b64.split_at(8);
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=32,i=7,s=2,v=2,c=4,r=2,C=1,m=1", h1)), 6, 3);
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("m=0,q=2", h2)), 0, 0);
    assert!(st.png(7).is_some() && st.png(0).is_none());
    assert_eq!(st.placements.len(), 1);
    assert_eq!((st.placements[0].image_id, st.placements[0].col, st.placements[0].row), (7, 6, 3));
}

#[test]
fn raw_pixels_of_the_wrong_length_are_dropped_not_a_panic() {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut st = GraphicsState::new();
    // 2x2 RGB needs 12 bytes: 15 is cut to 12, 6 is dropped.
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=24,i=1,s=2,v=2", &b64.encode([9u8; 15]))), 0, 0);
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=24,i=2,s=2,v=2", &b64.encode([9u8; 6]))), 0, 0);
    assert!(st.png(1).is_some());
    assert!(st.png(2).is_none());
}

#[test]
fn sending_an_image_again_gives_its_placement_a_new_version() {
    // tetron-ladybird sends new pixels under the same id (a page that finished
    // loading, video): the version tells the apphost and frontend to reload.
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=24,i=5,s=2,v=2,c=2,r=1,C=1", &b64.encode([1u8; 12]))), 0, 0);
    let v1 = st.placements[0].version;
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=24,i=5,s=2,v=2,c=2,r=1,C=1", &b64.encode([2u8; 12]))), 0, 0);
    assert_eq!(st.placements.len(), 1);
    assert!(st.placements[0].version > v1);
    // Transmit only (a=t) also updates the existing placement's version.
    let v2 = st.placements[0].version;
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=t,f=24,i=5,s=2,v=2", &b64.encode([3u8; 12]))), 0, 0);
    assert!(st.placements[0].version > v2);
}

#[test]
fn a_nul_after_the_base64_is_skipped_as_mpv_sends_it() {
    // mpv --vo=kitty: no image id, chunks, and a NUL ending the last chunk.
    use base64::Engine;
    let raw: Vec<u8> = (0..2 * 2 * 3).map(|i| i as u8).collect();
    let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
    let (first, rest) = b64.split_at(8);
    let mut st = GraphicsState::new();
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("a=T,f=24,s=2,v=2,C=1,q=2,m=1", first)), 0, 0);
    st.apply(&tetron_wm::kittygfx::parse_one(&apc("m=0", &format!("{rest}\0"))), 0, 0);
    assert!(st.png(0).is_some());
}
