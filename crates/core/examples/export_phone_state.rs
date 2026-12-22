//! Print the default Noraway presets, sequences and crosshair presets as JSON
//! for the Android app, so the phone and the PC use the same core data.
//!
//! The Android build script wraps this JSON as `window.NORAWAY_DATA = ...;`
//! and puts it into `android/app/src/main/assets/data.js`.

use noraway_core::crosshair::{build_presets, create_default_crosshair};
use noraway_core::presets::create_default_state;

fn main() {
    let state = create_default_state();
    let out = serde_json::json!({
        "source": "noraway-core",
        "version": env!("CARGO_PKG_VERSION"),
        "state": state,
        "crosshairPresets": build_presets(),
        "crosshairDefaults": create_default_crosshair(),
    });
    println!(
        "{}",
        serde_json::to_string(&out).unwrap_or_else(|_| "{}".to_string())
    );
}
