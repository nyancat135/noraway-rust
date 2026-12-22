//! Noraway (Rust + GPUI edition).
//!
//! Macro recorder/playback, raw input monitor, crosshair overlay and game
//! priority optimizer for Windows. The window and all screens are drawn with
//! GPUI. Windows input uses raw Win32 calls from the `platform::win` module.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod platform;
mod runtime;
mod ui;
mod updater;

/// The pad helpers are also reachable as `super::pads` from inside the UI module.
#[allow(unused_imports)]
pub use ui::pads;

use gpui::prelude::*;
use gpui::*;
use gpui_platform::application;

use ui::{NorawayApp, WINDOW_H, WINDOW_W};

fn main() {
    application().with_assets(assets::Assets).run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WINDOW_W), px(WINDOW_H)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from("Noraway")),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_decorations: Some(WindowDecorations::Client),
                window_min_size: Some(size(px(1140.), px(760.))),
                app_id: Some("noraway".to_string()),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| NorawayApp::new(window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
