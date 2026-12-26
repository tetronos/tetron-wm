//! Pictures as colour blocks, for terminals without Kitty graphics (WMSHARE-003).
//!
//! One cell shows two pixels, one above the other: `▀` paints the upper half in the text
//! colour and leaves the lower half to the background colour. The daemon has a better
//! picture-to-text converter in chafa, but this runs in the client, and the client of a
//! guest must not depend on a program that may be missing.

use crate::buffer::CellBuffer;
use crate::cell::{Cell, CellAttrs, Rgba};
use crate::geometry::Point;

/// A picture reduced to `cols` x `rows` cells: the colours of the upper and lower half of
/// each cell, row by row. Alpha is kept, so that what is below shows through.
#[derive(Clone, Debug, PartialEq)]
pub struct Blocks {
    pub cols: i32,
    pub rows: i32,
    halves: Vec<(Rgba, Rgba)>,
}

/// Reduce `png` (or the part `src` of it, as x, y, w, h in pixels) to blocks. `None` when
/// it can not be decoded or nothing of it is left.
pub fn blocks(png: &[u8], src: Option<[u32; 4]>, cols: i32, rows: i32) -> Option<Blocks> {
    if cols <= 0 || rows <= 0 {
        return None;
    }
    let img = image::load_from_memory(png).ok()?;
    let img = match src {
        Some([x, y, w, h]) => {
            let (x, y) = (x.min(img.width()), y.min(img.height()));
            img.crop_imm(x, y, w.min(img.width() - x), h.min(img.height() - y))
        }
        None => img,
    };
    if img.width() == 0 || img.height() == 0 {
        return None;
    }
    // Averages the pixels of each half cell, which is quick and does not flicker in videos.
    let small = img.thumbnail_exact(cols as u32, rows as u32 * 2).to_rgba8();
    let at = |x: i32, y: i32| {
        let [r, g, b, a] = small.get_pixel(x as u32, y as u32).0;
        Rgba::new(r, g, b, a)
    };
    let halves = (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y))).map(|(x, y)| (at(x, y * 2), at(x, y * 2 + 1))).collect();
    Some(Blocks { cols, rows, halves })
}

fn mean(a: Rgba, b: Rgba) -> Rgba {
    let m = |a: u8, b: u8| ((a as u16 + b as u16) / 2) as u8;
    Rgba::rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b))
}

impl Blocks {
    /// Draw onto `buf` with the top left corner at `at`.
    ///
    /// `under`: this is the wallpaper, which lies below the text. It then fills only cells
    /// with the terminal's own background, and a character there keeps its place.
    /// `vt`: a bare kernel console has no half blocks, so a cell gets one colour.
    pub fn draw(&self, buf: &mut CellBuffer, at: Point, under: bool, vt: bool) {
        for y in 0..self.rows {
            for x in 0..self.cols {
                let Some(&old) = buf.get(at.x + x, at.y + y) else { continue };
                if under && old.bg != Rgba::TERM_BG {
                    continue;
                }
                let (top, low) = self.halves[(y * self.cols + x) as usize];
                // Nothing of the picture here.
                if top.a == 0 && low.a == 0 {
                    continue;
                }
                let back = if old.bg.a == 0 { Rgba::rgb(0, 0, 0) } else { old.bg };
                let (top, low) = (top.over(back), low.over(back));
                let cell = if under && !matches!(old.ch, ' ' | '\0') {
                    Cell { bg: mean(top, low), ..old }
                } else if vt || top == low {
                    Cell { ch: ' ', fg: top, bg: mean(top, low), attrs: CellAttrs::default() }
                } else {
                    Cell { ch: crate::glyphs::UPPER_HALF, fg: top, bg: low, attrs: CellAttrs::default() }
                };
                buf.set(at.x + x, at.y + y, cell);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };
    const BLUE: Rgba = Rgba { r: 0, g: 0, b: 255, a: 255 };

    /// A PNG of `w` x `h` pixels with the colour `f` gives for each.
    pub(crate) fn png(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba(f(x, y)));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn halves() -> Vec<u8> {
        png(8, 8, |_, y| if y < 4 { [255, 0, 0, 255] } else { [0, 0, 255, 255] })
    }

    #[test]
    fn a_cell_shows_two_pixels() {
        let mut buf = CellBuffer::new(3, 2);
        blocks(&halves(), None, 2, 1).unwrap().draw(&mut buf, Point::new(1, 1), false, false);
        let c = *buf.get(1, 1).unwrap();
        assert_eq!((c.ch, c.fg, c.bg), ('▀', RED, BLUE));
        assert_eq!(buf.get(2, 1), Some(&c));
        assert_eq!(buf.get(0, 0), Some(&Cell::default()), "nothing outside the picture");
        // Two cells high: each one is a single colour.
        blocks(&halves(), None, 1, 2).unwrap().draw(&mut buf, Point::new(0, 0), false, false);
        assert_eq!((buf.get(0, 0).unwrap().bg, buf.get(0, 1).unwrap().bg), (RED, BLUE));
    }

    #[test]
    fn a_kernel_console_gets_one_colour_per_cell() {
        let mut buf = CellBuffer::new(1, 1);
        blocks(&halves(), None, 1, 1).unwrap().draw(&mut buf, Point::new(0, 0), false, true);
        let c = buf.get(0, 0).unwrap();
        assert_eq!((c.ch, c.bg), (' ', Rgba::rgb(127, 0, 127)));
    }

    #[test]
    fn only_the_wanted_part_is_drawn() {
        let mut buf = CellBuffer::new(1, 1);
        blocks(&halves(), Some([0, 4, 8, 4]), 1, 1).unwrap().draw(&mut buf, Point::new(0, 0), false, false);
        assert_eq!(buf.get(0, 0).unwrap().bg, BLUE);
        // A part outside the picture, and bytes that are no picture.
        assert!(blocks(&halves(), Some([9, 9, 4, 4]), 1, 1).is_none());
        assert!(blocks(b"no picture", None, 1, 1).is_none());
    }

    #[test]
    fn transparent_pixels_show_the_cell_below() {
        let mut buf = CellBuffer::new(1, 1);
        let old = Cell { ch: 'x', bg: Rgba::rgb(9, 9, 9), ..Cell::default() };
        buf.set(0, 0, old);
        blocks(&png(2, 2, |_, _| [255, 0, 0, 0]), None, 1, 1).unwrap().draw(&mut buf, Point::new(0, 0), false, false);
        assert_eq!(buf.get(0, 0), Some(&old));
    }

    #[test]
    fn the_wallpaper_stays_below_windows_and_text() {
        let mut buf = CellBuffer::new(3, 1);
        let desk = Cell { bg: Rgba::TERM_BG, ..Cell::default() };
        let window = Cell { ch: ' ', bg: Rgba::rgb(20, 20, 20), ..Cell::default() };
        buf.set(0, 0, desk);
        buf.set(1, 0, Cell { ch: 'T', ..desk });
        buf.set(2, 0, window);
        blocks(&halves(), None, 3, 1).unwrap().draw(&mut buf, Point::new(0, 0), true, false);
        assert_eq!(buf.get(0, 0).unwrap().ch, '▀');
        let label = buf.get(1, 0).unwrap();
        assert_eq!((label.ch, label.bg), ('T', Rgba::rgb(127, 0, 127)), "an icon label stays readable");
        assert_eq!(buf.get(2, 0), Some(&window));
    }
}
