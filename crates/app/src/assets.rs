//! Embedded assets. Every screen is drawn with the active UI colour style and
//! the system fonts. The only picture files are the character look arts
//! (`characters/midnight-blade.webp`, `characters/moonlight-blade.webp`,
//! `characters/onyx-blade.webp` and `characters/pearl-blade.webp`), built into
//! the exe and shown only when one of the optional character looks is active.
//! All other screens and styles draw no picture files. User pictures are read
//! from the app data folder (see `character_art`).

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

const MIDNIGHT_BLADE: &str = "characters/midnight-blade.webp";
const MOONLIGHT_BLADE: &str = "characters/moonlight-blade.webp";
const ONYX_BLADE: &str = "characters/onyx-blade.webp";
const PEARL_BLADE: &str = "characters/pearl-blade.webp";

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let data: &'static [u8] = match path {
            MIDNIGHT_BLADE => include_bytes!("../assets/characters/midnight-blade.webp"),
            MOONLIGHT_BLADE => include_bytes!("../assets/characters/moonlight-blade.webp"),
            ONYX_BLADE => include_bytes!("../assets/characters/onyx-blade.webp"),
            PEARL_BLADE => include_bytes!("../assets/characters/pearl-blade.webp"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(data)))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![
            MIDNIGHT_BLADE.into(),
            MOONLIGHT_BLADE.into(),
            ONYX_BLADE.into(),
            PEARL_BLADE.into(),
        ])
    }
}
