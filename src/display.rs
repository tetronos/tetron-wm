//! What the client's display can show, in one shared place.
//!
//! The client owns the real terminal, so it is the only process that can detect
//! the display (colour depth, bare kernel VT, graphics). It sends a
//! [`ClientCaps`] to the daemon right after attaching (`ClientMsg::Caps`), and
//! the daemon stores it here as a process-global, the same pattern as
//! `theme::current()` and `iconset::style()`. Render code then asks this module
//! instead of reading `TERM` or guessing per widget:
//!
//! - `theme::current()` adapts the palette to [`depth`] (see `theme::adapt`),
//!   so every widget gets colours that survive the client's quantizer.
//! - `wallpaper` picks chafa's colour mode and symbol set from [`get`].
//!
//! Extending: add a `#[serde(default)]` field to [`ClientCaps`] (an older
//! daemon ignores unknown fields; an older client leaves the default), detect it
//! in `terminal::Caps::detect`, and read it here. Prefer fields to new enum
//! variants: an unknown variant fails the whole message parse.

use serde::{Deserialize, Serialize};
use std::sync::{OnceLock, RwLock};

/// How many colours the client terminal can show. Ordered from least to most,
/// so `depth >= ColorDepth::Ansi256` reads naturally.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorDepth {
    /// Black and white: no colour SGR at all, only attributes (reverse, bold,
    /// dim, underline). `NO_COLOR`, `TETRON_WM_COLORS=mono`, dumb/vt100 terminals.
    Mono,
    /// The 16 ANSI colours (8 backgrounds on a bare kernel VT).
    Ansi16,
    /// The xterm 256-colour palette.
    Ansi256,
    /// 24-bit colour. The default, so a daemon that never hears from a client
    /// (or hears from an older one) renders exactly as before.
    #[default]
    TrueColor,
}

impl ColorDepth {
    /// Parse a `TETRON_WM_COLORS` value. `None` means "auto" (or unrecognised),
    /// so detection carries on with the other signals.
    pub fn parse(v: &str) -> Option<ColorDepth> {
        match v.trim().to_ascii_lowercase().as_str() {
            "mono" | "2" | "none" | "bw" => Some(ColorDepth::Mono),
            "16" | "ansi16" | "8" => Some(ColorDepth::Ansi16),
            "256" | "ansi256" => Some(ColorDepth::Ansi256),
            "truecolor" | "24bit" | "16m" => Some(ColorDepth::TrueColor),
            _ => None,
        }
    }

    /// Short name for logs and the Settings/about display.
    pub fn name(self) -> &'static str {
        match self {
            ColorDepth::Mono => "mono",
            ColorDepth::Ansi16 => "16",
            ColorDepth::Ansi256 => "256",
            ColorDepth::TrueColor => "truecolor",
        }
    }
}

/// The display facts the client sends the daemon. Every field is
/// `#[serde(default)]` so either side can be older than the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientCaps {
    #[serde(default)]
    pub colors: ColorDepth,
    /// A bare kernel VT (`TERM=linux`): PSF fonts with no half blocks, 8
    /// background colours. Used for the wallpaper symbol set and glyph choices.
    #[serde(default)]
    pub vt: bool,
    /// The terminal accepts Kitty graphics (image icons, image viewer).
    #[serde(default)]
    pub kitty_graphics: bool,
    /// The terminal draws Kitty images placed below cell backgrounds (z under
    /// -1073741824) under them, as the spec says: VTium, kitty, Ghostty. Lets the
    /// wallpaper be a real picture behind the desktop cells.
    #[serde(default)]
    pub image_layers: bool,
    /// One cell's size in pixels (width, height) from TIOCGWINSZ; 0 when the
    /// terminal does not say. Sizes the picture wallpaper to the screen.
    #[serde(default)]
    pub cell_px: (u16, u16),
    /// The client reads `FrameMsg::spans`, so the daemon may send cells packed
    /// instead of in `changes`. A wire fact, not a display one: the daemon
    /// takes it out before the caps reach the session.
    #[serde(default)]
    pub packed_cells: bool,
    /// The client runs on a plain kernel console with a writable framebuffer,
    /// so it can hand the screen to fbi or mpv ("View full screen", "Play full
    /// screen"). False under kmscon, GUI terminals, ssh and tmux.
    #[serde(default)]
    pub fb_console: bool,
    /// The client's stdin is a kernel VT, so a full screen program can take the
    /// screen directly (also true on a console with no framebuffer device).
    #[serde(default)]
    pub vt_console: bool,
    /// A writable `/dev/fb0` exists (fbi, fim, fbgs, cvlc).
    #[serde(default)]
    pub fb_device: bool,
    /// A DRM card this user can open exists (mpv --vo=drm).
    #[serde(default)]
    pub drm_device: bool,
    /// A full screen waiter answers on this machine (`fullscreen` module), so
    /// "Play full screen" works from kmscon by handing the video to a spare VT.
    #[serde(default)]
    pub fullscreen_waiter: bool,
    /// `TETRON_WM_COLORS` set the depth for this client, so the `colors`
    /// setting does not override it.
    #[serde(default)]
    pub colors_forced: bool,
    /// The client runs on VTium and knows the display's size in pixels and
    /// the base cell (`CSI 15 t`, `CSI 16 t`), so it can set the console text
    /// size (Settings > Display > Console text size).
    #[serde(default)]
    pub console_zoom: bool,
}

/// Console text size (Settings > Display, config `console_text_size`): how
/// big VTium draws text. `Default` keeps the size `/etc/vtium/vtium.conf`
/// sets (TetronOS: DejaVu Sans Mono 14, as kmscon); the others follow the
/// display's resolution. The client asks VTium for it with `CSI 8 ; rows ; 0 t`
/// (needs `allow-window-ops`, which tetronos-console turns on).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConsoleTextSize {
    #[default]
    Default,
    Small,
    Medium,
    Large,
    XLarge,
}

impl ConsoleTextSize {
    /// Every size, in the order the Settings row cycles them.
    pub const ALL: [ConsoleTextSize; 5] = [Self::Default, Self::Small, Self::Medium, Self::Large, Self::XLarge];

    /// Read a config value; unknown values are `None` (the caller uses Default).
    pub fn parse(s: &str) -> Option<ConsoleTextSize> {
        Self::ALL.into_iter().find(|v| v.name().eq_ignore_ascii_case(s.trim()))
    }

    /// The config value.
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::XLarge => "xlarge",
        }
    }

    /// The Settings label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
            Self::XLarge => "Extra large",
        }
    }

    /// Cell height in pixels on a 1080-line display; `None` for Default.
    fn cell_h_1080(self) -> Option<u32> {
        match self {
            Self::Default => None,
            Self::Small => Some(12),
            Self::Medium => Some(16),
            Self::Large => Some(20),
            Self::XLarge => Some(24),
        }
    }

    /// The rows to ask VTium for on a display `display_h` pixels tall whose
    /// base cell (the vtium.conf size) is `base_h` pixels tall. Named sizes
    /// grow with taller displays (a 4K panel gets twice the pixels of 1080p)
    /// and never shrink below their 1080p size, so text stays readable on
    /// small screens; Default asks for the base grid, which undoes a zoom.
    pub fn rows(self, display_h: u32, base_h: u32) -> u32 {
        let cell = match self.cell_h_1080() {
            Some(c) => c * display_h.max(1080) / 1080,
            None => base_h,
        };
        (display_h / cell.max(6)).max(10)
    }
}

/// The 16 ANSI colours as the Linux console (VGA text mode) renders them. The
/// one palette both the client quantizer (`terminal`) and the 16-colour
/// wallpaper parser (`wallpaper`) use, so a colour survives the round trip.
pub const VGA16: [crate::cell::Rgba; 16] = {
    use crate::cell::Rgba;
    const fn c(r: u8, g: u8, b: u8) -> Rgba { Rgba { r, g, b, a: 255 } }
    [
        c(0, 0, 0), c(170, 0, 0), c(0, 170, 0), c(170, 85, 0),
        c(0, 0, 170), c(170, 0, 170), c(0, 170, 170), c(170, 170, 170),
        c(85, 85, 85), c(255, 85, 85), c(85, 255, 85), c(255, 255, 85),
        c(85, 85, 255), c(255, 85, 255), c(85, 255, 255), c(255, 255, 255),
    ]
};

fn slot() -> &'static RwLock<ClientCaps> {
    static CAPS: OnceLock<RwLock<ClientCaps>> = OnceLock::new();
    CAPS.get_or_init(|| RwLock::new(ClientCaps::default()))
}

/// The attached client's display (daemon side). Defaults until a client reports.
pub fn get() -> ClientCaps {
    *slot().read().unwrap()
}

/// The attached client's colour depth (daemon side).
pub fn depth() -> ColorDepth {
    get().colors
}

/// Record the attached client's display. Returns whether anything changed, so
/// the caller only rebuilds what depends on it (wallpaper) when needed.
pub fn set(caps: ClientCaps) -> bool {
    let mut cur = slot().write().unwrap();
    let changed = *cur != caps;
    *cur = caps;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_text_size_rows_follow_the_display() {
        use ConsoleTextSize::*;
        // ThinkpadP1: 1920x1080, vtium.conf cell 7x14 (77 rows, as kmscon).
        assert_eq!(Default.rows(1080, 14), 77);
        assert_eq!(Small.rows(1080, 14), 90);
        assert_eq!(Medium.rows(1080, 14), 67);
        assert_eq!(Large.rows(1080, 14), 54);
        assert_eq!(XLarge.rows(1080, 14), 45);
        // A 4K panel: twice the pixels per cell, the same rows.
        assert_eq!(Medium.rows(2160, 14), 67);
        // Small displays keep the 1080p cell (the VM's 800 lines: 16 px), never fewer than 10 rows.
        assert_eq!(Medium.rows(800, 14), 50);
        assert_eq!(XLarge.rows(100, 14), 10);
        for v in ConsoleTextSize::ALL {
            assert_eq!(ConsoleTextSize::parse(v.name()), Some(v));
        }
        assert_eq!(ConsoleTextSize::parse(" Large "), Some(Large));
        assert_eq!(ConsoleTextSize::parse("huge"), None);
    }

    #[test]
    fn parse_accepts_the_documented_spellings() {
        assert_eq!(ColorDepth::parse("mono"), Some(ColorDepth::Mono));
        assert_eq!(ColorDepth::parse(" 2 "), Some(ColorDepth::Mono));
        assert_eq!(ColorDepth::parse("16"), Some(ColorDepth::Ansi16));
        assert_eq!(ColorDepth::parse("256"), Some(ColorDepth::Ansi256));
        assert_eq!(ColorDepth::parse("TrueColor"), Some(ColorDepth::TrueColor));
        assert_eq!(ColorDepth::parse("auto"), None);
        assert_eq!(ColorDepth::parse(""), None);
    }

    #[test]
    fn depth_orders_least_to_most() {
        assert!(ColorDepth::Mono < ColorDepth::Ansi16);
        assert!(ColorDepth::Ansi16 < ColorDepth::Ansi256);
        assert!(ColorDepth::Ansi256 < ColorDepth::TrueColor);
    }

    #[test]
    fn caps_wire_format_tolerates_missing_and_unknown_fields() {
        // An older client sends nothing we know: everything defaults.
        let c: ClientCaps = serde_json::from_str("{}").unwrap();
        assert_eq!(c, ClientCaps::default());
        // A newer client sends a field we do not know yet: ignored.
        let c: ClientCaps = serde_json::from_str(r#"{"colors":"ansi16","vt":true,"future":1}"#).unwrap();
        assert_eq!(c.colors, ColorDepth::Ansi16);
        assert!(c.vt);
    }
}
