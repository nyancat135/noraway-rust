//! UI colour styles and animation setting, shared by the PC build and the
//! Android app. Every style has a full colour set (background, card, accent,
//! accent 2, text, muted text, border, glow). The 15 normal styles come first,
//! then four optional character looks (Midnight blade, Moonlight blade, Onyx
//! blade and Pearl blade), and Custom is last: the user picks six colours and
//! the rest is derived from them. The default style stays Dark.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeStyle {
    #[default]
    Dark,
    Midnight,
    NeonPurple,
    CyberTeal,
    Crimson,
    Emerald,
    Amber,
    PinkMagenta,
    IceWhite,
    Light,
    Ocean,
    Sunset,
    PurpleGold,
    Carbon,
    Miku,
    MidnightBlade,
    MoonlightBlade,
    OnyxBlade,
    PearlBlade,
    Custom,
}

impl ThemeStyle {
    /// The 15 normal styles, the four optional character looks, then Custom.
    pub const ALL: [ThemeStyle; 20] = [
        ThemeStyle::Dark,
        ThemeStyle::Midnight,
        ThemeStyle::NeonPurple,
        ThemeStyle::CyberTeal,
        ThemeStyle::Crimson,
        ThemeStyle::Emerald,
        ThemeStyle::Amber,
        ThemeStyle::PinkMagenta,
        ThemeStyle::IceWhite,
        ThemeStyle::Light,
        ThemeStyle::Ocean,
        ThemeStyle::Sunset,
        ThemeStyle::PurpleGold,
        ThemeStyle::Carbon,
        ThemeStyle::Miku,
        ThemeStyle::MidnightBlade,
        ThemeStyle::MoonlightBlade,
        ThemeStyle::OnyxBlade,
        ThemeStyle::PearlBlade,
        ThemeStyle::Custom,
    ];

    pub const BUILT_IN: [ThemeStyle; 19] = [
        ThemeStyle::Dark,
        ThemeStyle::Midnight,
        ThemeStyle::NeonPurple,
        ThemeStyle::CyberTeal,
        ThemeStyle::Crimson,
        ThemeStyle::Emerald,
        ThemeStyle::Amber,
        ThemeStyle::PinkMagenta,
        ThemeStyle::IceWhite,
        ThemeStyle::Light,
        ThemeStyle::Ocean,
        ThemeStyle::Sunset,
        ThemeStyle::PurpleGold,
        ThemeStyle::Carbon,
        ThemeStyle::Miku,
        ThemeStyle::MidnightBlade,
        ThemeStyle::MoonlightBlade,
        ThemeStyle::OnyxBlade,
        ThemeStyle::PearlBlade,
    ];

    /// Stable id, also used in the state file and on the phone.
    pub fn id(self) -> &'static str {
        match self {
            ThemeStyle::Dark => "dark",
            ThemeStyle::Midnight => "midnight",
            ThemeStyle::NeonPurple => "neon-purple",
            ThemeStyle::CyberTeal => "cyber-teal",
            ThemeStyle::Crimson => "crimson",
            ThemeStyle::Emerald => "emerald",
            ThemeStyle::Amber => "amber",
            ThemeStyle::PinkMagenta => "pink-magenta",
            ThemeStyle::IceWhite => "ice-white",
            ThemeStyle::Light => "light",
            ThemeStyle::Ocean => "ocean",
            ThemeStyle::Sunset => "sunset",
            ThemeStyle::PurpleGold => "purple-gold",
            ThemeStyle::Carbon => "carbon",
            ThemeStyle::Miku => "miku",
            ThemeStyle::MidnightBlade => "midnight-blade",
            ThemeStyle::MoonlightBlade => "moonlight-blade",
            ThemeStyle::OnyxBlade => "onyx-blade",
            ThemeStyle::PearlBlade => "pearl-blade",
            ThemeStyle::Custom => "custom",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeStyle::Dark => "Noraway dark",
            ThemeStyle::Midnight => "Midnight blue",
            ThemeStyle::NeonPurple => "Neon purple",
            ThemeStyle::CyberTeal => "Cyber teal",
            ThemeStyle::Crimson => "Crimson",
            ThemeStyle::Emerald => "Emerald",
            ThemeStyle::Amber => "Amber",
            ThemeStyle::PinkMagenta => "Pink magenta",
            ThemeStyle::IceWhite => "Ice white",
            ThemeStyle::Light => "Light mode",
            ThemeStyle::Ocean => "Ocean",
            ThemeStyle::Sunset => "Sunset",
            ThemeStyle::PurpleGold => "Purple gold",
            ThemeStyle::Carbon => "Carbon black",
            ThemeStyle::Miku => "Miku teal pink",
            ThemeStyle::MidnightBlade => "Midnight blade",
            ThemeStyle::MoonlightBlade => "Moonlight blade",
            ThemeStyle::OnyxBlade => "Onyx blade",
            ThemeStyle::PearlBlade => "Pearl blade",
            ThemeStyle::Custom => "Custom",
        }
    }

    pub fn from_id(id: &str) -> Option<ThemeStyle> {
        ThemeStyle::ALL.into_iter().find(|s| s.id() == id)
    }

    /// True for the four optional character looks: Midnight blade, Moonlight
    /// blade, Onyx blade and Pearl blade. They work like every other style; on
    /// top of the colours they add character art to the welcome screen.
    pub fn is_character_look(self) -> bool {
        matches!(
            self,
            ThemeStyle::MidnightBlade
                | ThemeStyle::MoonlightBlade
                | ThemeStyle::OnyxBlade
                | ThemeStyle::PearlBlade
        )
    }

    /// Art file name of a character look (without folder). The PC build uses
    /// `characters/<file>` and the Android app uses `char-<file>`.
    pub fn character_art(self) -> Option<&'static str> {
        match self {
            ThemeStyle::MidnightBlade => Some("midnight-blade.webp"),
            ThemeStyle::MoonlightBlade => Some("moonlight-blade.webp"),
            ThemeStyle::OnyxBlade => Some("onyx-blade.webp"),
            ThemeStyle::PearlBlade => Some("pearl-blade.webp"),
            _ => None,
        }
    }

    /// One-line look caption for the picker tile and the welcome art panel.
    pub fn look_caption(self) -> &'static str {
        match self {
            ThemeStyle::MidnightBlade => "White bob, black blindfold, black dress, katana",
            ThemeStyle::MoonlightBlade => "White hair, white dress, lace boots, white katana",
            ThemeStyle::OnyxBlade => "Black dress, blindfold, katana, dark studio",
            ThemeStyle::PearlBlade => "White lace dress, white hair, white katana",
            ThemeStyle::Dark => "The default Noraway look",
            _ => "",
        }
    }

    /// Full colours of a built-in style. Custom is handled by `resolve`.
    pub fn built_in_colors(self) -> ThemeColors {
        match self {
            ThemeStyle::Dark => ThemeColors { bg: "#0d0d0f".into(), card: "#17181b".into(), accent: "#f1f2f4".into(), accent2: "#8a8f9c".into(), text: "#f4f4f6".into(), muted: "#9c9da5".into(), border: "#2a2b30".into(), glow: "#f1f2f4".into() },
            ThemeStyle::Midnight => ThemeColors { bg: "#08111f".into(), card: "#0f1b2e".into(), accent: "#5aa7ff".into(), accent2: "#8f7bff".into(), text: "#eaf2ff".into(), muted: "#93a4bd".into(), border: "#1f3352".into(), glow: "#5aa7ff".into() },
            ThemeStyle::NeonPurple => ThemeColors { bg: "#0d0818".into(), card: "#171028".into(), accent: "#b06bff".into(), accent2: "#ff5ce1".into(), text: "#f3ecff".into(), muted: "#a698c4".into(), border: "#2e2150".into(), glow: "#b06bff".into() },
            ThemeStyle::CyberTeal => ThemeColors { bg: "#051315".into(), card: "#0b2124".into(), accent: "#25f0d2".into(), accent2: "#41a6ff".into(), text: "#e6fffb".into(), muted: "#8fb3b0".into(), border: "#184247".into(), glow: "#25f0d2".into() },
            ThemeStyle::Crimson => ThemeColors { bg: "#140809".into(), card: "#211012".into(), accent: "#ff4d5e".into(), accent2: "#ff9a6b".into(), text: "#fff0f1".into(), muted: "#c49a9d".into(), border: "#45202a".into(), glow: "#ff4d5e".into() },
            ThemeStyle::Emerald => ThemeColors { bg: "#06130c".into(), card: "#0c2116".into(), accent: "#35e08a".into(), accent2: "#b6f36a".into(), text: "#ecfff4".into(), muted: "#92b5a1".into(), border: "#1c4632".into(), glow: "#35e08a".into() },
            ThemeStyle::Amber => ThemeColors { bg: "#141005".into(), card: "#211a0b".into(), accent: "#ffb21f".into(), accent2: "#ffe066".into(), text: "#fff8e8".into(), muted: "#bda882".into(), border: "#4a3a18".into(), glow: "#ffb21f".into() },
            ThemeStyle::PinkMagenta => ThemeColors { bg: "#160814".into(), card: "#241026".into(), accent: "#ff4fb0".into(), accent2: "#ff7ad9".into(), text: "#fff0fa".into(), muted: "#c59ab8".into(), border: "#4a2350".into(), glow: "#ff4fb0".into() },
            ThemeStyle::IceWhite => ThemeColors { bg: "#eef3f9".into(), card: "#ffffff".into(), accent: "#2f6fed".into(), accent2: "#37b6d9".into(), text: "#0d1726".into(), muted: "#5b6a80".into(), border: "#cfdbea".into(), glow: "#2f6fed".into() },
            ThemeStyle::Light => ThemeColors { bg: "#f5f5f7".into(), card: "#ffffff".into(), accent: "#111214".into(), accent2: "#4c5bff".into(), text: "#14151a".into(), muted: "#666a75".into(), border: "#d9dae0".into(), glow: "#111214".into() },
            ThemeStyle::Ocean => ThemeColors { bg: "#041421".into(), card: "#0a2235".into(), accent: "#2cb8ff".into(), accent2: "#3ee6c4".into(), text: "#e9f7ff".into(), muted: "#8fb4c9".into(), border: "#16405c".into(), glow: "#2cb8ff".into() },
            ThemeStyle::Sunset => ThemeColors { bg: "#190b12".into(), card: "#28131e".into(), accent: "#ff7a45".into(), accent2: "#ff4d8d".into(), text: "#fff1ea".into(), muted: "#c9a09c".into(), border: "#4f2534".into(), glow: "#ff7a45".into() },
            ThemeStyle::PurpleGold => ThemeColors { bg: "#120c1c".into(), card: "#1d1430".into(), accent: "#c9a227".into(), accent2: "#9b5cff".into(), text: "#f8f2ff".into(), muted: "#b3a6c7".into(), border: "#382a52".into(), glow: "#c9a227".into() },
            ThemeStyle::Carbon => ThemeColors { bg: "#080808".into(), card: "#131313".into(), accent: "#e8e8e8".into(), accent2: "#7d7d7d".into(), text: "#f2f2f2".into(), muted: "#9a9a9a".into(), border: "#2b2b2b".into(), glow: "#e8e8e8".into() },
            ThemeStyle::Miku => ThemeColors { bg: "#08171c".into(), card: "#0e252c".into(), accent: "#39c5bb".into(), accent2: "#ff5fa2".into(), text: "#e8fffb".into(), muted: "#8db8b5".into(), border: "#1c464f".into(), glow: "#39c5bb".into() },
            // Optional character look: black and deep grey with small gold and red accents.
            ThemeStyle::MidnightBlade => ThemeColors { bg: "#0b0b0e".into(), card: "#16161b".into(), accent: "#d8b25a".into(), accent2: "#c8323c".into(), text: "#f4f2ee".into(), muted: "#9c9aa4".into(), border: "#2d2d36".into(), glow: "#d8b25a".into() },
            // Optional character look: white and soft silver with a faint pink accent.
            ThemeStyle::MoonlightBlade => ThemeColors { bg: "#f5f3f6".into(), card: "#ffffff".into(), accent: "#8a93a6".into(), accent2: "#eaa2ba".into(), text: "#22222a".into(), muted: "#6b6c78".into(), border: "#dcd9e2".into(), glow: "#eaa2ba".into() },
            // Photo character look: near-black with silver and violet accents.
            ThemeStyle::OnyxBlade => ThemeColors { bg: "#08080a".into(), card: "#141417".into(), accent: "#e2e2e8".into(), accent2: "#9b8cff".into(), text: "#f5f5f7".into(), muted: "#9b9ba4".into(), border: "#2b2b32".into(), glow: "#e2e2e8".into() },
            // Photo character look: warm off-white with taupe and blush accents.
            ThemeStyle::PearlBlade => ThemeColors { bg: "#f4f1ee".into(), card: "#fffdfb".into(), accent: "#8f7a6a".into(), accent2: "#d9b8a8".into(), text: "#231f1d".into(), muted: "#756c67".into(), border: "#e2d9d2".into(), glow: "#d9b8a8".into() },
            ThemeStyle::Custom => CustomColors::default().colors(),
        }
    }
}

/// A full colour set. All values are `#rrggbb` strings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColors {
    pub bg: String,
    pub card: String,
    pub accent: String,
    pub accent2: String,
    pub text: String,
    pub muted: String,
    pub border: String,
    pub glow: String,
}

/// The six colours the user picks for the Custom style.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomColors {
    pub bg: String,
    pub card: String,
    pub accent: String,
    pub accent2: String,
    pub text: String,
    pub border: String,
}

impl Default for CustomColors {
    fn default() -> Self {
        Self {
            bg: "#0d0d0f".to_string(),
            card: "#17181b".to_string(),
            accent: "#f1f2f4".to_string(),
            accent2: "#8a8f9c".to_string(),
            text: "#f4f4f6".to_string(),
            border: "#2a2b30".to_string(),
        }
    }
}

impl CustomColors {
    /// Same six colours, each cleaned to `#rrggbb` (bad values fall back).
    pub fn normalized(&self) -> CustomColors {
        let def = CustomColors::default();
        CustomColors {
            bg: clean_or(&self.bg, &def.bg),
            card: clean_or(&self.card, &def.card),
            accent: clean_or(&self.accent, &def.accent),
            accent2: clean_or(&self.accent2, &def.accent2),
            text: clean_or(&self.text, &def.text),
            border: clean_or(&self.border, &def.border),
        }
    }

    /// The full colour set: muted text, glow and borders are derived.
    pub fn colors(&self) -> ThemeColors {
        let c = self.normalized();
        let muted = mix(&c.text, &c.bg, 0.45);
        ThemeColors {
            glow: c.accent.clone(),
            muted,
            bg: c.bg,
            card: c.card,
            accent: c.accent,
            accent2: c.accent2,
            text: c.text,
            border: c.border,
        }
    }
}

/// The saved UI style: chosen style, the custom colours, the animation switch
/// and the background see-through amount.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThemeState {
    pub style: ThemeStyle,
    pub custom: CustomColors,
    pub animations: bool,
    /// Panel see-through, 0.0 (solid panels, the default look) to 1.0 (panels
    /// let the character art show through). Text always stays solid.
    pub see_through: f32,
}

impl Default for ThemeState {
    fn default() -> Self {
        Self {
            style: ThemeStyle::Dark,
            custom: CustomColors::default(),
            animations: true,
            see_through: 0.0,
        }
    }
}

impl ThemeState {
    /// The colours that apply now.
    pub fn colors(&self) -> ThemeColors {
        match self.style {
            ThemeStyle::Custom => self.custom.colors(),
            other => other.built_in_colors(),
        }
    }

    pub fn style_name(&self) -> &'static str {
        self.style.name()
    }
}

/// Accept `#rgb` or `#rrggbb` (with or without `#`) and return `#rrggbb`.
pub fn normalize_hex(text: &str) -> Option<String> {
    let t = text.trim().trim_start_matches('#');
    if t.len() == 3 && t.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut out = String::from("#");
        for ch in t.chars() {
            out.push(ch.to_ascii_lowercase());
            out.push(ch.to_ascii_lowercase());
        }
        return Some(out);
    }
    if t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("#{}", t.to_ascii_lowercase()));
    }
    None
}

fn clean_or(value: &str, fallback: &str) -> String {
    normalize_hex(value).unwrap_or_else(|| fallback.to_string())
}

fn rgb(hex: &str) -> (u8, u8, u8) {
    match normalize_hex(hex) {
        Some(h) => {
            let n = u32::from_str_radix(&h[1..], 16).unwrap_or(0);
            (((n >> 16) & 255) as u8, ((n >> 8) & 255) as u8, (n & 255) as u8)
        }
        None => (0, 0, 0),
    }
}

fn hex(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Blend two colours: `t` = 0 gives `a`, `t` = 1 gives `b`.
pub fn mix(a: &str, b: &str, t: f32) -> String {
    let (ar, ag, ab) = rgb(a);
    let (br, bg, bb) = rgb(b);
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    hex(m(ar, br), m(ag, bg), m(ab, bb))
}

/// Readable ink (text) colour for a filled accent button.
pub fn ink_for(accent: &str) -> String {
    let (r, g, b) = rgb(accent);
    let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
    if lum > 0.55 { "#0d0d0f".to_string() } else { "#ffffff".to_string() }
}

/// Read a saved theme block. Unknown styles or bad colours fall back safely.
pub fn normalize_theme(v: Option<&Value>) -> ThemeState {
    let mut t = ThemeState::default();
    let Some(obj) = v.and_then(Value::as_object) else {
        return t;
    };
    if let Some(style) = obj.get("style").and_then(Value::as_str).and_then(ThemeStyle::from_id) {
        t.style = style;
    }
    if let Some(c) = obj.get("custom").and_then(Value::as_object) {
        let s = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("");
        let def = CustomColors::default();
        t.custom = CustomColors {
            bg: clean_or(s("bg"), &def.bg),
            card: clean_or(s("card"), &def.card),
            accent: clean_or(s("accent"), &def.accent),
            accent2: clean_or(s("accent2"), &def.accent2),
            text: clean_or(s("text"), &def.text),
            border: clean_or(s("border"), &def.border),
        };
    }
    if let Some(a) = obj.get("animations").and_then(Value::as_bool) {
        t.animations = a;
    }
    if let Some(v) = obj.get("seeThrough").and_then(Value::as_f64) {
        if v.is_finite() {
            t.see_through = ((v as f32).clamp(0.0, 1.0) * 100.0).round() / 100.0;
        }
    }
    t
}

/// JSON list of every style for the phone app (`data.js`), so the phone and
/// the PC build use the same colours.
pub fn styles_json() -> Value {
    let list: Vec<Value> = ThemeStyle::ALL
        .iter()
        .map(|s| {
            let c = s.built_in_colors();
            json!({
                "id": s.id(),
                "name": s.name(),
                "character": s.is_character_look(),
                "art": s.character_art(),
                "caption": s.look_caption(),
                "colors": c,
            })
        })
        .collect();
    json!({
        "all": list,
        "customDefaults": CustomColors::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_fifteen_styles_four_character_looks_and_custom() {
        assert_eq!(ThemeStyle::BUILT_IN.len(), 19);
        assert_eq!(ThemeStyle::ALL.len(), 20);
        assert_eq!(ThemeStyle::ALL[15], ThemeStyle::MidnightBlade);
        assert_eq!(ThemeStyle::ALL[16], ThemeStyle::MoonlightBlade);
        assert_eq!(ThemeStyle::ALL[17], ThemeStyle::OnyxBlade);
        assert_eq!(ThemeStyle::ALL[18], ThemeStyle::PearlBlade);
        assert_eq!(ThemeStyle::ALL[19], ThemeStyle::Custom);
        let mut ids: Vec<&str> = ThemeStyle::ALL.iter().map(|s| s.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 20);
        for s in ThemeStyle::ALL {
            assert!(!s.name().is_empty());
        }
    }

    #[test]
    fn character_looks_are_optional_and_have_art() {
        // The normal default stays the default and is not a character look.
        assert_eq!(ThemeState::default().style, ThemeStyle::Dark);
        assert!(!ThemeStyle::Dark.is_character_look());
        let looks: Vec<ThemeStyle> = ThemeStyle::ALL.into_iter().filter(|s| s.is_character_look()).collect();
        assert_eq!(looks, vec![ThemeStyle::MidnightBlade, ThemeStyle::MoonlightBlade, ThemeStyle::OnyxBlade, ThemeStyle::PearlBlade]);
        for s in ThemeStyle::ALL {
            if s.is_character_look() {
                let art = s.character_art().expect("character look needs art");
                assert!(art.ends_with(".webp"), "{} art", s.id());
                assert!(!s.look_caption().is_empty(), "{} caption", s.id());
            } else {
                assert!(s.character_art().is_none(), "{} has no art", s.id());
            }
            // Every style round-trips through its saved id.
            assert_eq!(ThemeStyle::from_id(s.id()), Some(s));
        }
        // Dark look: black and deep grey with gold and red accents.
        let dark = ThemeStyle::MidnightBlade.built_in_colors();
        assert_eq!(dark.bg, "#0b0b0e");
        assert_eq!(dark.accent, "#d8b25a");
        assert_eq!(dark.accent2, "#c8323c");
        // Light look: white and soft silver with a faint pink accent.
        let light = ThemeStyle::MoonlightBlade.built_in_colors();
        assert_eq!(light.card, "#ffffff");
        assert_eq!(light.accent, "#8a93a6");
        assert_eq!(light.accent2, "#eaa2ba");
        // New photo looks keep their own names and art files.
        assert_eq!(ThemeStyle::OnyxBlade.character_art(), Some("onyx-blade.webp"));
        assert_eq!(ThemeStyle::PearlBlade.character_art(), Some("pearl-blade.webp"));
        assert_eq!(ThemeStyle::OnyxBlade.built_in_colors().bg, "#08080a");
        assert_eq!(ThemeStyle::PearlBlade.built_in_colors().card, "#fffdfb");
    }

    #[test]
    fn every_built_in_palette_is_valid() {
        for s in ThemeStyle::BUILT_IN {
            let c = s.built_in_colors();
            for (name, v) in [
                ("bg", &c.bg), ("card", &c.card), ("accent", &c.accent), ("accent2", &c.accent2),
                ("text", &c.text), ("muted", &c.muted), ("border", &c.border), ("glow", &c.glow),
            ] {
                assert_eq!(normalize_hex(v).as_deref(), Some(v.as_str()), "{} {name}", s.id());
            }
            assert_ne!(c.bg, c.card, "{} bg and card must differ", s.id());
            assert_ne!(c.text, c.bg, "{} text and bg must differ", s.id());
        }
    }

    #[test]
    fn default_style_is_the_current_dark_look() {
        let t = ThemeState::default();
        assert_eq!(t.style, ThemeStyle::Dark);
        assert!(t.animations);
        let c = t.colors();
        assert_eq!(c.bg, "#0d0d0f");
        assert_eq!(c.card, "#17181b");
        assert_eq!(c.accent, "#f1f2f4");
        assert_eq!(c.text, "#f4f4f6");
    }

    #[test]
    fn custom_style_uses_the_picked_colours() {
        let t = ThemeState {
            style: ThemeStyle::Custom,
            custom: CustomColors {
                bg: "#102030".into(),
                card: "#203040".into(),
                accent: "#ff0000".into(),
                accent2: "#00ff00".into(),
                text: "#ffffff".into(),
                border: "#405060".into(),
            },
            animations: false,
            see_through: 0.0,
        };
        let c = t.colors();
        assert_eq!(c.bg, "#102030");
        assert_eq!(c.card, "#203040");
        assert_eq!(c.accent, "#ff0000");
        assert_eq!(c.accent2, "#00ff00");
        assert_eq!(c.text, "#ffffff");
        assert_eq!(c.border, "#405060");
        assert_eq!(c.glow, "#ff0000");
        assert!(!t.animations);
        // Muted text is derived between text and background.
        assert_ne!(c.muted, c.text);
        assert_ne!(c.muted, c.bg);
    }

    #[test]
    fn normalize_theme_cleans_bad_values() {
        let raw = json!({
            "style": "neon-purple",
            "animations": false,
            "custom": { "bg": "#ABC", "card": "not a colour", "accent": "#112233" }
        });
        let t = normalize_theme(Some(&raw));
        assert_eq!(t.style, ThemeStyle::NeonPurple);
        assert!(!t.animations);
        assert_eq!(t.custom.bg, "#aabbcc");
        assert_eq!(t.custom.card, CustomColors::default().card);
        assert_eq!(t.custom.accent, "#112233");

        let bad = json!({ "style": "does-not-exist", "animations": "yes" });
        let t2 = normalize_theme(Some(&bad));
        assert_eq!(t2.style, ThemeStyle::Dark);
        assert!(t2.animations);
        assert_eq!(normalize_theme(None), ThemeState::default());
    }

    #[test]
    fn see_through_defaults_to_zero_and_clamps() {
        let d = ThemeState::default();
        assert_eq!(d.see_through, 0.0);
        // Old saved files without the field keep solid panels.
        let old = normalize_theme(Some(&json!({ "style": "midnight-blade", "animations": true })));
        assert_eq!(old.style, ThemeStyle::MidnightBlade);
        assert_eq!(old.see_through, 0.0);
        let half = normalize_theme(Some(&json!({ "style": "midnight-blade", "seeThrough": 0.55 })));
        assert_eq!(half.see_through, 0.55);
        let high = normalize_theme(Some(&json!({ "seeThrough": 5 })));
        assert_eq!(high.see_through, 1.0);
        let low = normalize_theme(Some(&json!({ "seeThrough": -2 })));
        assert_eq!(low.see_through, 0.0);
        let nan = normalize_theme(Some(&json!({ "seeThrough": "lots" })));
        assert_eq!(nan.see_through, 0.0);
        // The value is saved and loaded with the theme.
        let mut saved = ThemeState::default();
        saved.see_through = 0.4;
        let text = serde_json::to_string(&saved).unwrap();
        assert!(text.contains("\"seeThrough\":0.4"), "{text}");
        let back: ThemeState = serde_json::from_str(&text).unwrap();
        assert_eq!(back.see_through, 0.4);
    }

    #[test]
    fn ink_contrasts_with_the_accent() {
        assert_eq!(ink_for("#f1f2f4"), "#0d0d0f");
        assert_eq!(ink_for("#111214"), "#ffffff");
        assert_eq!(ink_for("#ff4fb0"), "#0d0d0f");
    }

    #[test]
    fn styles_json_lists_all_styles() {
        let v = styles_json();
        assert_eq!(v["all"].as_array().unwrap().len(), 20);
        assert_eq!(v["all"][0]["id"], "dark");
        assert_eq!(v["all"][0]["character"], false);
        assert_eq!(v["all"][15]["id"], "midnight-blade");
        assert_eq!(v["all"][15]["character"], true);
        assert_eq!(v["all"][15]["art"], "midnight-blade.webp");
        assert_eq!(v["all"][16]["id"], "moonlight-blade");
        assert_eq!(v["all"][16]["character"], true);
        assert_eq!(v["all"][16]["art"], "moonlight-blade.webp");
        assert_eq!(v["all"][17]["id"], "onyx-blade");
        assert_eq!(v["all"][17]["character"], true);
        assert_eq!(v["all"][17]["art"], "onyx-blade.webp");
        assert_eq!(v["all"][18]["id"], "pearl-blade");
        assert_eq!(v["all"][18]["character"], true);
        assert_eq!(v["all"][18]["art"], "pearl-blade.webp");
        assert_eq!(v["all"][19]["id"], "custom");
        assert_eq!(v["all"][19]["character"], false);
    }
}
