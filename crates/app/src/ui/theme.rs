//! Colours and type sizes shared by every screen.
//!
//! The constants below are the default (Noraway dark) palette of the Electron
//! Noraway (src/styles.css). `c()` and `ca()` map those default values to the
//! active UI colour style, so every screen follows the theme that the user
//! picks on the Theme screen (or in the phone app's Settings).

use std::sync::{OnceLock, RwLock};

use gpui::{Hsla, rgb};
use noraway_core::theme::{ThemeState, ink_for, mix, normalize_hex};

pub const BG: u32 = 0x0d0d0f;
pub const CARD: u32 = 0x17181b;
pub const CARD_2: u32 = 0x1d1e22;
pub const INSET: u32 = 0x111214;
pub const BORDER: u32 = 0x2a2b30;
pub const BORDER_SOFT: u32 = 0x202126;
pub const TEXT: u32 = 0xf4f4f6;
pub const MUTED: u32 = 0x9c9da5;
pub const DIM: u32 = 0x6e6f78;
pub const ACCENT: u32 = 0xf1f2f4;
/// Sentinel value for "ink on a filled accent button". It is mapped to the
/// active style's ink colour, so `c(ACCENT_INK)` follows every theme.
pub const ACCENT_INK: u32 = 0x000001;
pub const GOOD: u32 = 0x8ee6a8;
pub const WARN: u32 = 0xf0c36a;
pub const DANGER: u32 = 0xf08a8a;
pub const HOVER: u32 = 0x23242a;
pub const GHOST_BORDER: u32 = 0x34353c;

#[derive(Clone, Copy)]
struct Resolved {
    bg: u32,
    card: u32,
    card2: u32,
    inset: u32,
    border: u32,
    border_soft: u32,
    text: u32,
    muted: u32,
    dim: u32,
    accent: u32,
    accent2: u32,
    ink: u32,
    accent_hi: u32,
    hover: u32,
    /// 0.0 = solid panels (default), 1.0 = panels let the art show through.
    see_through: f32,
}

impl Resolved {
    fn from_theme(t: &ThemeState) -> Self {
        let c = t.colors();
        let u = |s: &str| hex_to_u32(s).unwrap_or(0);
        let accent = u(&c.accent);
        let (ar, ag, ab) = (((accent >> 16) & 255) as f32, ((accent >> 8) & 255) as f32, (accent & 255) as f32);
        let accent_lum = (0.299 * ar + 0.587 * ag + 0.114 * ab) / 255.0;
        let accent_hi = if accent_lum > 0.55 {
            mix(&c.accent, "#ffffff", 0.6)
        } else {
            mix(&c.accent, "#ffffff", 0.18)
        };
        Self {
            bg: u(&c.bg),
            card: u(&c.card),
            card2: u(&mix(&c.card, &c.text, 0.06)),
            inset: u(&mix(&c.bg, &c.card, 0.5)),
            border: u(&c.border),
            border_soft: u(&mix(&c.border, &c.bg, 0.45)),
            text: u(&c.text),
            muted: u(&c.muted),
            dim: u(&mix(&c.muted, &c.bg, 0.42)),
            accent,
            accent2: u(&c.accent2),
            ink: u(&ink_for(&c.accent)),
            accent_hi: u(&accent_hi),
            hover: u(&mix(&c.card, &c.text, 0.09)),
            see_through: t.see_through.clamp(0.0, 1.0),
        }
    }
}

/// Alpha for a panel surface (cards, nested boxes, bars). Text colours always
/// stay at full opacity. At 100% a soft tint stays behind the text so labels
/// and controls stay readable over the character art.
fn panel_alpha(r: &Resolved, hex: u32) -> f32 {
    let t = r.see_through.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 1.0;
    }
    match hex {
        // Card surface.
        0x17181b => 1.0 - 0.82 * t,
        // Nested cards, chips and tiles.
        0x1d1e22 | 0x1e1f24 | 0x1b1c20 | 0x1c1d21 | 0x22242b => 1.0 - 0.76 * t,
        // Inset boxes, inputs and table rows.
        0x111214 => 1.0 - 0.74 * t,
        _ => 1.0,
    }
}

fn hex_to_u32(s: &str) -> Option<u32> {
    let h = normalize_hex(s)?;
    u32::from_str_radix(&h[1..], 16).ok()
}

static ACTIVE: OnceLock<RwLock<Resolved>> = OnceLock::new();

fn active() -> &'static RwLock<Resolved> {
    ACTIVE.get_or_init(|| RwLock::new(Resolved::from_theme(&ThemeState::default())))
}

/// Switch the whole PC UI to the colours of this style.
pub fn apply_theme(t: &ThemeState) {
    if let Ok(mut guard) = active().write() {
        *guard = Resolved::from_theme(t);
    }
}

fn map_hex(r: &Resolved, hex: u32) -> u32 {
    match hex {
        0x0d0d0f => r.bg,
        0x17181b => r.card,
        0x1d1e22 | 0x1e1f24 | 0x1b1c20 | 0x1c1d21 | 0x22242b => r.card2,
        0x111214 => r.inset,
        0x2a2b30 => r.border,
        0x202126 => r.border_soft,
        0xf4f4f6 => r.text,
        0x9c9da5 => r.muted,
        0x6e6f78 => r.dim,
        0xf1f2f4 => r.accent,
        0x23242a | 0x23242b | 0x24252b | 0x26272d => r.hover,
        0x34353c | 0x33343b | 0x3a3b42 => r.border,
        0x14151a | 0x111216 => r.bg,
        0xffffff => r.accent_hi,
        0x000001 => r.ink,
        // Status colours stay the same in every style.
        0x8ee6a8 | 0xf0c36a | 0xf08a8a | 0x7c2a2a => hex,
        _ => hex,
    }
}

/// Colour for a default-palette value, following the active style. Panel
/// surfaces follow the background see-through slider; text keeps full opacity.
pub fn c(hex: u32) -> Hsla {
    let (mapped, alpha) = match active().read() {
        Ok(r) => (map_hex(&r, hex), panel_alpha(&r, hex)),
        Err(_) => (hex, 1.0),
    };
    let mut h: Hsla = rgb(mapped).into();
    h.a = alpha;
    h
}

/// Same colour with an alpha value (0.0 .. 1.0).
pub fn ca(hex: u32, alpha: f32) -> Hsla {
    let mut h: Hsla = c(hex);
    h.a = alpha.clamp(0.0, 1.0);
    h
}

pub fn clear() -> Hsla {
    ca(0x000000, 0.0)
}

pub const RADIUS: f32 = 16.0;
pub const RADIUS_SM: f32 = 11.0;
