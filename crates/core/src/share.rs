//! Share codes shared by the PC and the phone.
//!
//! A crosshair code is `NAW1-` and a theme code is `NAWT1-`, each followed by
//! base64url (no padding) of the settings as JSON. No server and no account
//! are needed: copy the text to another PC or phone and apply it there.

use crate::crosshair::{
    ARM_LIMITS, DOT_SIZE_LIMITS, GAP_LIMITS, OPACITY_LIMITS, OUTLINE_THICKNESS_LIMITS,
    ROTATION_LIMITS, SCALE_LIMITS, THICKNESS_LIMITS, is_hex_color,
};
use crate::theme::{ThemeState, ThemeStyle};
use crate::types::CrosshairConfig;

pub const SHARE_PREFIX: &str = "NAW1-";
/// Theme share codes start with this prefix instead of `NAW1-`.
pub const THEME_SHARE_PREFIX: &str = "NAWT1-";
/// Longest code that is accepted. A normal custom crosshair is about 230 chars.
pub const SHARE_MAX_CHARS: usize = 600;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64url_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(B64[(n & 63) as usize] as char);
        }
    }
    out
}

fn b64_val(ch: u8) -> Option<u32> {
    match ch {
        b'A'..=b'Z' => Some((ch - b'A') as u32),
        b'a'..=b'z' => Some((ch - b'a' + 26) as u32),
        b'0'..=b'9' => Some((ch - b'0' + 52) as u32),
        b'-' | b'+' => Some(62),
        b'_' | b'/' => Some(63),
        _ => None,
    }
}

fn b64url_decode(text: &str) -> Option<Vec<u8>> {
    let mut clean = Vec::new();
    for ch in text.bytes() {
        if ch == b'=' || ch.is_ascii_whitespace() {
            continue;
        }
        clean.push(ch);
    }
    if clean.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let mut n = 0u32;
        for (i, ch) in chunk.iter().enumerate() {
            let v = b64_val(*ch)?;
            n |= v << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

fn clamp_num(value: f32, limits: (f32, f32), fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(limits.0, limits.1)
    } else {
        fallback
    }
}

/// Clamp every value so a code from another person cannot make a wild crosshair.
pub fn sanitize_crosshair(mut cfg: CrosshairConfig) -> CrosshairConfig {
    let base = crate::crosshair::default_custom_crosshair();
    cfg.dot_size = clamp_num(cfg.dot_size, DOT_SIZE_LIMITS, base.dot_size);
    cfg.arm_top = clamp_num(cfg.arm_top, ARM_LIMITS, base.arm_top);
    cfg.arm_bottom = clamp_num(cfg.arm_bottom, ARM_LIMITS, base.arm_bottom);
    cfg.arm_left = clamp_num(cfg.arm_left, ARM_LIMITS, base.arm_left);
    cfg.arm_right = clamp_num(cfg.arm_right, ARM_LIMITS, base.arm_right);
    cfg.thickness = clamp_num(cfg.thickness, THICKNESS_LIMITS, base.thickness);
    cfg.gap = clamp_num(cfg.gap, GAP_LIMITS, base.gap);
    cfg.outline_thickness = clamp_num(cfg.outline_thickness, OUTLINE_THICKNESS_LIMITS, base.outline_thickness);
    cfg.opacity = clamp_num(cfg.opacity, OPACITY_LIMITS, base.opacity);
    cfg.outline_opacity = clamp_num(cfg.outline_opacity, OPACITY_LIMITS, base.outline_opacity);
    cfg.dot_opacity = clamp_num(cfg.dot_opacity, OPACITY_LIMITS, base.dot_opacity);
    cfg.rotation = clamp_num(cfg.rotation, ROTATION_LIMITS, base.rotation);
    cfg.scale = clamp_num(cfg.scale, SCALE_LIMITS, base.scale);
    if !is_hex_color(&cfg.color) {
        cfg.color = "#ffffff".to_string();
    } else {
        cfg.color = cfg.color.to_ascii_lowercase();
    }
    cfg
}

/// Encode a crosshair as a short text code that the PC and the phone can read.
pub fn encode_crosshair(cfg: &CrosshairConfig) -> String {
    let clean = sanitize_crosshair(cfg.clone());
    let json = serde_json::to_string(&clean).unwrap_or_default();
    format!("{SHARE_PREFIX}{}", b64url_encode(json.as_bytes()))
}

/// Read a share code back. A bad code is an error with a plain reason.
pub fn decode_crosshair(text: &str) -> Result<CrosshairConfig, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Type or paste a share code first.".to_string());
    }
    if trimmed.chars().count() > SHARE_MAX_CHARS {
        return Err("That text is too long to be a share code.".to_string());
    }
    let upper = trimmed.to_ascii_uppercase();
    if upper.starts_with(THEME_SHARE_PREFIX) {
        return Err("That is a theme share code, not a crosshair code. Paste it in the Theme share code box.".to_string());
    }
    if !upper.starts_with(SHARE_PREFIX) {
        return Err("That is not a Noraway share code. It must start with NAW1-.".to_string());
    }
    let body = &trimmed[SHARE_PREFIX.len()..];
    let bytes = b64url_decode(body).ok_or_else(|| "The share code is damaged. Copy the whole code again.".to_string())?;
    let json = String::from_utf8(bytes).map_err(|_| "The share code is damaged. Copy the whole code again.".to_string())?;
    let cfg: CrosshairConfig = serde_json::from_str(&json)
        .map_err(|_| "The share code does not hold a valid crosshair. Copy the whole code again.".to_string())?;
    Ok(sanitize_crosshair(cfg))
}

/// Encode a theme (colour style, custom colours, animation switch and
/// see-through amount) as a short text code that the PC and the phone can read.
pub fn encode_theme(theme: &ThemeState) -> String {
    let json = serde_json::to_string(theme).unwrap_or_default();
    format!("{THEME_SHARE_PREFIX}{}", b64url_encode(json.as_bytes()))
}

/// Read a theme share code back. A bad code is an error with a plain reason;
/// a code of the other kind (crosshair) says where it belongs.
pub fn decode_theme(text: &str) -> Result<ThemeState, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Type or paste a theme share code first.".to_string());
    }
    if trimmed.chars().count() > SHARE_MAX_CHARS {
        return Err("That text is too long to be a theme share code.".to_string());
    }
    let upper = trimmed.to_ascii_uppercase();
    if upper.starts_with(SHARE_PREFIX) {
        return Err("That is a crosshair share code, not a theme code. Paste it in the Crosshair share code box.".to_string());
    }
    if !upper.starts_with(THEME_SHARE_PREFIX) {
        return Err("That is not a Noraway theme code. It must start with NAWT1-.".to_string());
    }
    let body = &trimmed[THEME_SHARE_PREFIX.len()..];
    let bytes = b64url_decode(body)
        .ok_or_else(|| "The theme code is damaged. Copy the whole code again.".to_string())?;
    let json = String::from_utf8(bytes)
        .map_err(|_| "The theme code is damaged. Copy the whole code again.".to_string())?;
    let value: serde_json::Value = serde_json::from_str(&json)
        .map_err(|_| "The theme code does not hold a valid theme. Copy the whole code again.".to_string())?;
    let Some(obj) = value.as_object() else {
        return Err("The theme code does not hold a valid theme. Copy the whole code again.".to_string());
    };
    let style = obj.get("style").and_then(|v| v.as_str()).unwrap_or("");
    if ThemeStyle::from_id(style).is_none() {
        return Err("The theme code has an unknown colour style.".to_string());
    }
    Ok(crate::theme::normalize_theme(Some(&value)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crosshair::{build_presets, default_custom_crosshair};

    #[test]
    fn base64_round_trip() {
        for text in ["", "a", "ab", "abc", "hello world", "plus+slash/and=equals"] {
            let enc = b64url_encode(text.as_bytes());
            assert!(!enc.contains('+') && !enc.contains('/') && !enc.contains('='), "{enc}");
            let back = b64url_decode(&enc).unwrap();
            assert_eq!(String::from_utf8(back).unwrap(), text);
        }
        assert!(b64url_decode("A").is_none());
        assert!(b64url_decode("!!!!").is_none());
    }

    #[test]
    fn crosshair_round_trips_through_a_share_code() {
        let mut cfg = default_custom_crosshair();
        cfg.shape = crate::types::CrosshairShape::Brackets;
        cfg.color = "#FF5FC8".to_string();
        cfg.rotation = 45.0;
        cfg.opacity = 0.3;
        cfg.outline_opacity = 0.4;
        cfg.dot_opacity = 0.25;
        let code = encode_crosshair(&cfg);
        assert!(code.starts_with("NAW1-"));
        assert!(code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        let back = decode_crosshair(&code).unwrap();
        assert_eq!(back.shape, cfg.shape);
        assert_eq!(back.color, "#ff5fc8");
        assert_eq!(back.rotation, 45.0);
        assert_eq!(back.opacity, 0.3);
        assert_eq!(back.outline_opacity, 0.4);
        assert_eq!(back.dot_opacity, 0.25);
    }

    #[test]
    fn every_ready_preset_survives_a_share_code() {
        for preset in build_presets() {
            let code = encode_crosshair(&preset.config);
            let back = decode_crosshair(&format!("  {code}\n")).unwrap();
            assert_eq!(back, sanitize_crosshair(preset.config.clone()), "{}", preset.name);
        }
    }

    #[test]
    fn bad_codes_say_why() {
        assert!(decode_crosshair("").unwrap_err().contains("paste"));
        assert!(decode_crosshair("hello").unwrap_err().contains("NAW1-"));
        assert!(decode_crosshair("NAW1-!!!!").unwrap_err().contains("damaged"));
        assert!(decode_crosshair("NAW1-aGVsbG8").unwrap_err().contains("valid crosshair"));
        assert!(decode_crosshair(&"NAW1-".to_string().chars().chain(std::iter::repeat('A').take(700)).collect::<String>())
            .unwrap_err()
            .contains("too long"));
    }

    #[test]
    fn wild_values_are_clamped() {
        let mut cfg = default_custom_crosshair();
        cfg.dot_size = 9999.0;
        cfg.arm_top = -50.0;
        cfg.opacity = 12.0;
        cfg.outline_opacity = -3.0;
        cfg.dot_opacity = 9.0;
        cfg.scale = 50.0;
        cfg.color = "not-a-colour".to_string();
        let back = decode_crosshair(&encode_crosshair(&cfg)).unwrap();
        assert_eq!(back.dot_size, DOT_SIZE_LIMITS.1);
        assert_eq!(back.arm_top, ARM_LIMITS.0);
        assert_eq!(back.opacity, OPACITY_LIMITS.1);
        assert_eq!(back.outline_opacity, OPACITY_LIMITS.0);
        assert_eq!(back.dot_opacity, OPACITY_LIMITS.1);
        assert_eq!(back.scale, SCALE_LIMITS.1);
        assert_eq!(back.color, "#ffffff");
    }

    #[test]
    fn theme_round_trips_through_a_share_code() {
        let mut t = ThemeState::default();
        t.style = ThemeStyle::NeonPurple;
        t.animations = false;
        t.see_through = 0.65;
        t.custom.bg = "#102030".to_string();
        let code = encode_theme(&t);
        assert!(code.starts_with("NAWT1-"));
        assert!(code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert!(code.chars().count() <= SHARE_MAX_CHARS);
        let back = decode_theme(&format!("  {code}\n")).unwrap();
        assert_eq!(back, t);
        // Every style survives a code too.
        for style in ThemeStyle::ALL {
            let mut t2 = ThemeState::default();
            t2.style = style;
            assert_eq!(decode_theme(&encode_theme(&t2)).unwrap(), t2, "{style:?}");
        }
    }

    #[test]
    fn bad_theme_codes_and_the_wrong_code_kind_say_why() {
        assert!(decode_theme("").unwrap_err().contains("paste"));
        assert!(decode_theme("hello").unwrap_err().contains("NAWT1-"));
        assert!(decode_theme("NAWT1-!!!!").unwrap_err().contains("damaged"));
        assert!(decode_theme(&format!("NAWT1-{}", "A".repeat(700))).unwrap_err().contains("too long"));
        let garbage = format!("NAWT1-{}", b64url_encode(b"not json"));
        assert!(decode_theme(&garbage).unwrap_err().contains("valid theme"));
        let not_obj = format!("NAWT1-{}", b64url_encode(b"[1,2]"));
        assert!(decode_theme(&not_obj).unwrap_err().contains("valid theme"));
        let unknown = format!("NAWT1-{}", b64url_encode(br#"{"style":"nope"}"#));
        assert!(decode_theme(&unknown).unwrap_err().contains("unknown colour style"));

        // A crosshair code in the theme box and a theme code in the crosshair box.
        let cross = encode_crosshair(&default_custom_crosshair());
        assert!(decode_theme(&cross).unwrap_err().contains("crosshair share code"));
        let theme = encode_theme(&ThemeState::default());
        assert!(decode_crosshair(&theme).unwrap_err().contains("theme share code"));
    }

    #[test]
    fn wild_theme_values_are_cleaned() {
        let raw = serde_json::json!({
            "style": "custom",
            "custom": { "bg": "#AABBCC", "card": "zzz", "accent": "#112233" },
            "animations": "yes",
            "seeThrough": 9.0
        });
        let code = format!("NAWT1-{}", b64url_encode(serde_json::to_string(&raw).unwrap().as_bytes()));
        let back = decode_theme(&code).unwrap();
        assert_eq!(back.style, ThemeStyle::Custom);
        assert_eq!(back.custom.bg, "#aabbcc");
        assert_eq!(back.custom.card, crate::theme::CustomColors::default().card);
        assert_eq!(back.custom.accent, "#112233");
        assert!(back.animations);
        assert_eq!(back.see_through, 1.0);
    }
}
