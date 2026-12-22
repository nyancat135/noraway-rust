//! Noraway (Rust + GPUI edition).
//!
//! Macro recorder/playback, raw input monitor, crosshair overlay and game
//! priority optimizer for Windows. The window and all screens are drawn with
//! GPUI. Windows input uses raw Win32 calls from the `platform::win` module.
//!
//! Command line:
//!   `noraway --version`          print the version and exit
//!   `noraway --smoke-check FILE` check the basics, write a short report to FILE and exit
//!                                (exit code 1 when a check fails)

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

/// Check the basics without opening a window: version, state folder and state file.
fn smoke_report() -> Result<String, String> {
    let version = updater::app_version();
    let mut lines = vec![format!("Noraway {version} ({}/{})", std::env::consts::OS, std::env::consts::ARCH)];
    lines.push(format!("Version: OK ({version})"));
    let dir = noraway_core::state::state_dir();
    let probe = dir.join(format!("noraway-smoke-{}.tmp", std::process::id()));
    match std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&probe, b"ok"))
        .and_then(|_| std::fs::remove_file(&probe))
    {
        Ok(()) => lines.push(format!("State folder: OK ({})", dir.display())),
        Err(e) => {
            lines.push(format!("State folder: FAILED ({e})"));
            return Err(lines.join("\n"));
        }
    }
    let state = noraway_core::state::state_file_path();
    lines.push(format!(
        "State file: {} ({})",
        state.display(),
        if state.exists() { "present" } else { "not saved yet" }
    ));
    lines.push("Smoke check: OK".to_string());
    Ok(lines.join("\n"))
}

/// Handle `--version` and `--smoke-check [FILE]`. Returns the text to print and
/// an optional file path for the report; `None` means start the normal app.
fn cli_mode() -> Option<Result<(String, Option<std::path::PathBuf>), String>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let smoke = args.iter().any(|a| a == "--smoke-check");
    let version = args.iter().any(|a| a == "--version" || a == "-V");
    if !smoke && !version {
        return None;
    }
    if version && !smoke {
        let text = format!(
            "Noraway {} ({}/{})",
            updater::app_version(),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        return Some(Ok((text, None)));
    }
    let out_path = args
        .iter()
        .skip_while(|a| a.as_str() != "--smoke-check")
        .skip(1)
        .find(|a| !a.starts_with('-'))
        .map(std::path::PathBuf::from);
    Some(smoke_report().map(|text| (text, out_path)))
}

fn main() {
    if let Some(result) = cli_mode() {
        match result {
            Ok((text, out_path)) => {
                if let Some(path) = out_path {
                    if let Err(e) = std::fs::write(&path, format!("{text}\n")) {
                        eprintln!("Noraway smoke check could not write the report: {e}");
                        std::process::exit(1);
                    }
                }
                println!("{text}");
                return;
            }
            Err(text) => {
                println!("{text}");
                eprintln!("{text}");
                std::process::exit(1);
            }
        }
    }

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
