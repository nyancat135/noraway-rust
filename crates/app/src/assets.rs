//! Embedded assets. Noraway bundles no picture or font files: every screen is
//! drawn with the active UI colour style and the system fonts, so the asset
//! source is empty. It stays here so the GPUI asset hook is still in place.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, _path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(None)
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
