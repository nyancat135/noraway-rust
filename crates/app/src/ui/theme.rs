//! Colours and type sizes shared by every screen. Same palette as the
//! Electron Noraway (src/styles.css).

use gpui::{Hsla, Rgba, rgb, rgba};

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
pub const ACCENT_INK: u32 = 0x0d0d0f;
pub const GOOD: u32 = 0x8ee6a8;
pub const WARN: u32 = 0xf0c36a;
pub const DANGER: u32 = 0xf08a8a;
pub const HOVER: u32 = 0x23242a;
pub const GHOST_BORDER: u32 = 0x34353c;

/// Opaque colour from a 0xRRGGBB value.
pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Same colour with an alpha value (0.0 .. 1.0).
pub fn ca(hex: u32, alpha: f32) -> Hsla {
    let mut h: Hsla = rgb(hex).into();
    h.a = alpha.clamp(0.0, 1.0);
    h
}

pub fn clear() -> Rgba {
    rgba(0x00000000)
}

pub const RADIUS: f32 = 16.0;
pub const RADIUS_SM: f32 = 11.0;
