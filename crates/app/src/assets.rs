//! Embedded assets. Every screen is drawn with the active UI colour style and
//! the system fonts. The only picture files are the two character look arts
//! (`characters/midnight-blade.webp` and `characters/moonlight-blade.webp`),
//! built into the exe and shown only when one of the two optional character
//! looks is active. All other screens and styles draw no picture files.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

const MIDNIGHT_BLADE: &str = "characters/midnight-blade.webp";
const MOONLIGHT_BLADE: &str = "characters/moonlight-blade.webp";

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let data: &'static [u8] = match path {
            MIDNIGHT_BLADE => include_bytes!("../assets/characters/midnight-blade.webp"),
            MOONLIGHT_BLADE => include_bytes!("../assets/characters/moonlight-blade.webp"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(data)))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![MIDNIGHT_BLADE.into(), MOONLIGHT_BLADE.into()])
    }
}
