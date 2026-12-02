//! Programmatic file-type icons, drawn as PNGs and rendered through the image
//! layer (Kitty graphics) so desktop / file-manager icons are crisp instead of a
//! single terminal glyph.
//!
//! The PNG is exactly the pixel size of the icon's cell box (the caller passes
//! cells times the terminal's real cell size), so the terminal never stretches
//! it. The artwork is a square centred in that box with clear space around it:
//! a page with a folded corner and a type emblem, a folder for directories, a
//! terminal window for executables. Shapes are polygons in unit coordinates,
//! filled at `SS` times the size and scaled down, which anti-aliases the edges;
//! a blurred copy of the silhouette gives a soft drop shadow.

use crate::openwith::Role;
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};

type Px = Rgba<u8>;
type Pt = (f32, f32);

/// Supersampling factor: shapes are filled at this multiple of the final size.
const SS: u32 = 4;
/// Artwork side as a fraction of the shorter box side.
const ART_FRAC: f32 = 0.76;

const PAGE: Px = Rgba([246, 248, 251, 255]);
const PAGE_EDGE: Px = Rgba([196, 204, 218, 255]);
const FOLD: Px = Rgba([218, 224, 234, 255]);
const SHADOW: Px = Rgba([0, 0, 0, 110]);

/// Emblem colour for a role.
fn accent(role: Role) -> Px {
    match role {
        Role::Directory => Rgba([74, 144, 217, 255]),
        Role::Image => Rgba([46, 160, 112, 255]),
        Role::Audio => Rgba([140, 92, 210, 255]),
        Role::Video => Rgba([214, 72, 96, 255]),
        Role::Archive => Rgba([206, 146, 48, 255]),
        Role::Pdf => Rgba([206, 56, 56, 255]),
        Role::Code => Rgba([58, 110, 180, 255]),
        Role::Executable => Rgba([80, 200, 120, 255]),
        Role::Text => Rgba([130, 140, 158, 255]),
        Role::Other => Rgba([150, 158, 172, 255]),
    }
}

/// Render the icon for `role` as PNG bytes sized `w × h` pixels: the artwork
/// square centred horizontally, resting on the bottom edge (next to the label).
pub fn role_icon_png(role: Role, w: u32, h: u32) -> Option<Vec<u8>> {
    if w == 0 || h == 0 {
        return None;
    }
    let side = ((w.min(h) as f32 * ART_FRAC) as u32).max(8);
    let art = draw_art(role, side);
    let mut out = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
    let x = (w.saturating_sub(side)) / 2;
    let y = h.saturating_sub(side);
    imageops::overlay(&mut out, &art, x as i64, y as i64);
    encode(&out)
}

/// The artwork for `role` as a `side × side` image.
fn draw_art(role: Role, side: u32) -> RgbaImage {
    let n = side * SS;
    let shapes = shapes(role);
    // Shadow: the silhouette (every shape that casts one), offset down, blurred.
    let mut shadow = Canvas::new(n);
    for s in shapes.iter().filter(|s| s.shadow) {
        let moved: Vec<Pt> = s.poly.iter().map(|&(x, y)| (x + 0.01, y + 0.025)).collect();
        shadow.fill(&moved, &|_, _| SHADOW);
    }
    let mut c = Canvas { img: imageops::blur(&shadow.img, n as f32 * 0.02) };
    for s in &shapes {
        c.fill(&s.poly, &*s.paint);
    }
    imageops::resize(&c.img, side, side, FilterType::Triangle)
}

struct Shape {
    poly: Vec<Pt>,
    paint: Box<dyn Fn(f32, f32) -> Px>,
    shadow: bool,
}

fn solid(poly: Vec<Pt>, c: Px) -> Shape {
    Shape { poly, paint: Box::new(move |_, _| c), shadow: false }
}

/// Vertical gradient from `top` at `y0` to `bottom` at `y1`.
fn vgrad(poly: Vec<Pt>, top: Px, bottom: Px, y0: f32, y1: f32) -> Shape {
    Shape { poly, paint: Box::new(move |_, y| mix(top, bottom, (y - y0) / (y1 - y0))), shadow: false }
}

fn casting(mut s: Shape) -> Shape {
    s.shadow = true;
    s
}

/// Every shape of the icon, back to front, in unit coordinates (0..1 square).
fn shapes(role: Role) -> Vec<Shape> {
    let a = accent(role);
    match role {
        Role::Directory => folder(a),
        Role::Executable => terminal(a),
        _ => {
            let mut v = page();
            v.extend(emblem(role, a));
            v
        }
    }
}

fn folder(a: Px) -> Vec<Shape> {
    let back = shade(a, 0.72);
    let front_top = tint(a, 0.18);
    vec![
        casting(solid(rrect(0.06, 0.14, 0.44, 0.32, 0.04), back)),
        casting(solid(rrect(0.06, 0.22, 0.94, 0.86, 0.05), back)),
        // Paper peeking out of the folder.
        solid(rrect(0.12, 0.28, 0.88, 0.60, 0.02), PAGE),
        vgrad(rrect(0.06, 0.36, 0.94, 0.88, 0.05), front_top, a, 0.36, 0.88),
        // Highlight along the front panel's top edge.
        solid(rrect(0.08, 0.37, 0.92, 0.395, 0.01), tint(a, 0.42)),
    ]
}

fn terminal(a: Px) -> Vec<Shape> {
    let frame = Rgba([52, 58, 72, 255]);
    let screen = Rgba([24, 27, 36, 255]);
    vec![
        casting(solid(rrect(0.06, 0.16, 0.94, 0.86, 0.07), frame)),
        solid(rrect(0.10, 0.27, 0.90, 0.82, 0.03), screen),
        solid(circle(0.14, 0.215, 0.025), Rgba([236, 106, 94, 255])),
        solid(circle(0.22, 0.215, 0.025), Rgba([244, 190, 80, 255])),
        solid(circle(0.30, 0.215, 0.025), Rgba([98, 197, 84, 255])),
        // ">_" prompt.
        solid(line((0.20, 0.40), (0.34, 0.50), 0.055), a),
        solid(line((0.34, 0.50), (0.20, 0.60), 0.055), a),
        solid(rrect(0.40, 0.58, 0.58, 0.635, 0.01), a),
    ]
}

/// Page with a folded top-right corner.
fn page() -> Vec<Shape> {
    let (x0, y0, x1, y1, f) = (0.18, 0.05, 0.82, 0.93, 0.18);
    let outline = |i: f32| vec![(x0 + i, y0 + i), (x1 - f, y0 + i), (x1 - i, y0 + f), (x1 - i, y1 - i), (x0 + i, y1 - i)];
    let e = 0.015;
    vec![
        casting(solid(outline(0.0), PAGE_EDGE)),
        vgrad(outline(e), PAGE, shade(PAGE, 0.96), y0, y1),
        solid(vec![(x1 - f, y0), (x1 - f, y0 + f), (x1, y0 + f)], PAGE_EDGE),
        solid(vec![(x1 - f + e, y0 + 2.0 * e), (x1 - f + e, y0 + f - e), (x1 - 2.0 * e, y0 + f - e)], FOLD),
    ]
}

/// Ruled text lines, `n` of them from `y`, the last one shorter.
fn rules(n: usize, y: f32, c: Px) -> Vec<Shape> {
    (0..n)
        .map(|k| {
            let yy = y + k as f32 * 0.09;
            let x1 = if k + 1 == n { 0.56 } else { 0.72 };
            solid(rrect(0.28, yy, x1, yy + 0.035, 0.015), c)
        })
        .collect()
}

/// The type emblem drawn on the page.
fn emblem(role: Role, a: Px) -> Vec<Shape> {
    let faint = Rgba([a[0], a[1], a[2], 120]);
    match role {
        Role::Image => vec![
            vgrad(rrect(0.27, 0.36, 0.73, 0.76, 0.03), tint(a, 0.55), tint(a, 0.25), 0.36, 0.76),
            solid(circle(0.40, 0.48, 0.055), Rgba([255, 214, 90, 255])),
            solid(vec![(0.27, 0.76), (0.46, 0.54), (0.62, 0.76)], a),
            solid(vec![(0.48, 0.76), (0.62, 0.60), (0.73, 0.70), (0.73, 0.76)], shade(a, 0.75)),
        ],
        Role::Video => vec![
            solid(circle(0.50, 0.57, 0.19), a),
            solid(vec![(0.44, 0.47), (0.44, 0.67), (0.60, 0.57)], PAGE),
        ],
        Role::Audio => vec![
            solid(circle(0.40, 0.73, 0.065), a),
            solid(circle(0.63, 0.68, 0.065), a),
            solid(rrect(0.435, 0.40, 0.47, 0.73, 0.0), a),
            solid(rrect(0.665, 0.35, 0.70, 0.68, 0.0), a),
            solid(vec![(0.435, 0.40), (0.70, 0.35), (0.70, 0.43), (0.435, 0.48)], a),
        ],
        Role::Archive => {
            let mut v: Vec<Shape> = (0..6)
                .map(|k| {
                    let y = 0.08 + k as f32 * 0.06;
                    let x = if k % 2 == 0 { 0.45 } else { 0.50 };
                    solid(rrect(x, y, x + 0.05, y + 0.035, 0.01), a)
                })
                .collect();
            v.push(solid(rrect(0.40, 0.48, 0.60, 0.70, 0.03), a));
            v.push(solid(rrect(0.46, 0.55, 0.54, 0.60, 0.01), PAGE));
            v
        }
        Role::Pdf => {
            let mut v = rules(3, 0.30, faint);
            v.push(solid(rrect(0.24, 0.62, 0.76, 0.82, 0.03), a));
            v.push(solid(rrect(0.30, 0.70, 0.70, 0.74, 0.01), PAGE));
            v
        }
        Role::Code => vec![
            solid(line((0.38, 0.46), (0.28, 0.58), 0.05), a),
            solid(line((0.28, 0.58), (0.38, 0.70), 0.05), a),
            solid(line((0.62, 0.46), (0.72, 0.58), 0.05), a),
            solid(line((0.72, 0.58), (0.62, 0.70), 0.05), a),
            solid(line((0.54, 0.42), (0.46, 0.74), 0.045), tint(a, 0.3)),
        ],
        Role::Text => rules(5, 0.34, a),
        _ => rules(3, 0.42, faint),
    }
}

// ── geometry (unit coordinates) ─────────────────────────────────────────────

/// Rounded rectangle as a polygon, corner radius `r`.
fn rrect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Vec<Pt> {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    if r == 0.0 {
        return vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    }
    let corners = [(x1 - r, y0 + r, -90.0f32), (x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0)];
    let mut v = Vec::with_capacity(4 * 9);
    for (cx, cy, start) in corners {
        for k in 0..=8 {
            let t = (start + k as f32 * 90.0 / 8.0).to_radians();
            v.push((cx + r * t.cos(), cy + r * t.sin()));
        }
    }
    v
}

fn circle(cx: f32, cy: f32, r: f32) -> Vec<Pt> {
    (0..40)
        .map(|k| {
            let t = k as f32 / 40.0 * std::f32::consts::TAU;
            (cx + r * t.cos(), cy + r * t.sin())
        })
        .collect()
}

/// A stroke from `a` to `b`, `w` wide, with square ends extended by half the width.
fn line(a: Pt, b: Pt, w: f32) -> Vec<Pt> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (ux, uy) = (dx / len * w / 2.0, dy / len * w / 2.0);
    let (px, py) = (-uy, ux);
    vec![
        (a.0 - ux + px, a.1 - uy + py),
        (b.0 + ux + px, b.1 + uy + py),
        (b.0 + ux - px, b.1 + uy - py),
        (a.0 - ux - px, a.1 - uy - py),
    ]
}

// ── colour ──────────────────────────────────────────────────────────────────

fn mix(a: Px, b: Px, t: f32) -> Px {
    let t = t.clamp(0.0, 1.0);
    let ch = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    Rgba([ch(0), ch(1), ch(2), ch(3)])
}

/// Darken: multiply the colour channels by `k`.
fn shade(c: Px, k: f32) -> Px {
    Rgba([(c[0] as f32 * k) as u8, (c[1] as f32 * k) as u8, (c[2] as f32 * k) as u8, c[3]])
}

/// Lighten towards white by `t`.
fn tint(c: Px, t: f32) -> Px {
    mix(c, Rgba([255, 255, 255, c[3]]), t)
}

// ── raster ──────────────────────────────────────────────────────────────────

struct Canvas {
    img: RgbaImage,
}

impl Canvas {
    fn new(n: u32) -> Self {
        Canvas { img: RgbaImage::from_pixel(n, n, Rgba([0, 0, 0, 0])) }
    }

    /// Fill polygon `poly` (unit coordinates, even-odd rule), blending
    /// `paint(x, y)` over what is there.
    fn fill(&mut self, poly: &[Pt], paint: &dyn Fn(f32, f32) -> Px) {
        let n = self.img.width() as f32;
        let (mut lo_y, mut hi_y) = (f32::MAX, f32::MIN);
        for &(_, y) in poly {
            lo_y = lo_y.min(y);
            hi_y = hi_y.max(y);
        }
        let y_start = (lo_y * n).floor().max(0.0) as u32;
        let y_end = ((hi_y * n).ceil().min(n)) as u32;
        let mut xs: Vec<f32> = Vec::new();
        for py in y_start..y_end {
            let y = (py as f32 + 0.5) / n;
            xs.clear();
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                if (a.1 <= y) != (b.1 <= y) {
                    xs.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks(2) {
                let [l, r] = pair else { continue };
                let x0 = (l * n - 0.5).ceil().max(0.0) as u32;
                let x1 = ((r * n - 0.5).floor() + 1.0).clamp(0.0, n) as u32;
                for px in x0..x1 {
                    let src = paint((px as f32 + 0.5) / n, y);
                    blend(self.img.get_pixel_mut(px, py), src);
                }
            }
        }
    }
}

/// Source-over alpha blend of `src` onto `dst`.
fn blend(dst: &mut Px, src: Px) {
    let sa = src[3] as f32 / 255.0;
    let da = dst[3] as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        *dst = Rgba([0, 0, 0, 0]);
        return;
    }
    let ch = |i: usize| ((src[i] as f32 * sa + dst[i] as f32 * da * (1.0 - sa)) / oa).round() as u8;
    *dst = Rgba([ch(0), ch(1), ch(2), (oa * 255.0).round() as u8]);
}

fn encode(img: &RgbaImage) -> Option<Vec<u8>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROLES: [Role; 10] = [
        Role::Directory, Role::Image, Role::Audio, Role::Video, Role::Archive,
        Role::Pdf, Role::Text, Role::Code, Role::Executable, Role::Other,
    ];

    #[test]
    fn every_role_icon_is_a_valid_png_of_requested_size() {
        for role in ROLES {
            for (w, h) in [(160, 128), (96, 80), (216, 180), (12, 5)] {
                let png = role_icon_png(role, w, h).expect("icon encodes");
                let img = image::load_from_memory(&png).expect("valid PNG");
                use image::GenericImageView;
                assert_eq!(img.dimensions(), (w, h), "role {role:?}");
            }
        }
    }

    #[test]
    fn art_is_a_centred_square_not_stretched_to_the_box() {
        // A wide box: the art keeps its square, the sides stay clear.
        for role in ROLES {
            let png = role_icon_png(role, 240, 100).unwrap();
            let img = image::load_from_memory(&png).unwrap().to_rgba8();
            let opaque = |x: u32| (0..100).any(|y| img.get_pixel(x, y)[3] > 0);
            assert!(!opaque(0) && !opaque(239), "role {role:?} reaches the box sides");
            assert!(opaque(120), "role {role:?} draws nothing in the centre");
        }
    }

    #[test]
    fn zero_size_is_refused() {
        assert!(role_icon_png(Role::Text, 0, 10).is_none());
    }
}
