//! Embedded assets: the three controller pictures (original Noraway artwork,
//! copied from the Electron app) are compiled into the exe.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

const PAD_XBOX: &[u8] = include_bytes!("../assets/pads/pad-xbox.webp");
const PAD_PLAYSTATION: &[u8] = include_bytes!("../assets/pads/pad-playstation.webp");
const PAD_SWITCH: &[u8] = include_bytes!("../assets/pads/pad-switch.webp");

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let trimmed = path.trim_start_matches('/');
        let bytes: Option<&'static [u8]> = match trimmed {
            "pads/pad-xbox.webp" => Some(PAD_XBOX),
            "pads/pad-playstation.webp" => Some(PAD_PLAYSTATION),
            "pads/pad-switch.webp" => Some(PAD_SWITCH),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let prefix = path.trim_start_matches('/');
        let names: &[&str] = &["pads/pad-xbox.webp", "pads/pad-playstation.webp", "pads/pad-switch.webp"];
        Ok(names
            .iter()
            .filter(|n| prefix.is_empty() || n.starts_with(prefix) || prefix.starts_with(*n))
            .map(|n| SharedString::from(n.trim_start_matches(prefix).trim_start_matches('/').to_string()))
            .filter(|n| !n.is_empty())
            .collect())
    }
}
