//! Linux crosshair overlay.
//!
//! The live click-through overlay window is a raw Win32 window in the Windows
//! build and a system overlay view in the Android app. The Linux build does
//! not open a second transparent window. The Crosshair screen shows the live
//! preview and says clearly that the overlay over other apps is Windows and
//! Android only. Nothing crashes or hangs when the switch is used.

use noraway_core::types::CrosshairConfig;

use crate::runtime::OverlayControl;

pub struct OverlayHandle;

impl OverlayControl for OverlayHandle {
    fn set_overlay(&self, _enabled: bool, _config: &CrosshairConfig, _monitor: u32) {}
}
