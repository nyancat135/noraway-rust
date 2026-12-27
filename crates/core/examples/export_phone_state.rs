//! Print the default state and crosshair presets as JSON for the Android app,
//! so the phone and the PC use the same core data.
//!
//! The Android build script wraps this JSON as `window.NORAWAY_DATA = ...;`
//! and puts it into `android/app/src/main/assets/data.js`.

use noraway_core::crosshair::{build_presets, create_default_crosshair};
use noraway_core::defaults::create_default_state;
use noraway_core::gallery::build_gallery;
use noraway_core::theme::styles_json;

fn main() {
    let state = create_default_state();
    let out = serde_json::json!({
        "source": "noraway-core",
        "version": env!("CARGO_PKG_VERSION"),
        "state": state,
        "crosshairPresets": build_presets(),
        "crosshairGallery": build_gallery(),
        "crosshairDefaults": create_default_crosshair(),
        "themes": styles_json(),
    });
    println!(
        "{}",
        serde_json::to_string(&out).unwrap_or_else(|_| "{}".to_string())
    );
}
