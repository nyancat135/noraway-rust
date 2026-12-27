//! Windows platform layer for Noraway.
//!
//! Everything here is native Rust against the Win32 API (crate `windows`):
//! no helper executable, no Node, no native addon.

pub mod autostart;
pub mod elevate;
pub mod gamepad;
pub mod icon;
pub mod installed;
pub mod optimize;
pub mod overlay;
pub mod rawin;
pub mod readiness;
pub mod speed;
pub mod sysload;
pub mod system_boost;
pub mod tray;

use std::sync::atomic::AtomicU32;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;

use noraway_core::types::*;

use crate::runtime::{Command, OverlayControl, PlatformBridge, Runtime, Shared, engine_loop, make_runtime};
use noraway_core::crosshair::default_custom_crosshair;

/// Input filter window in milliseconds. The "Optimize" profile sets it to 0,
/// otherwise the saved 12 ms value is used.
pub static FILTER_MS: AtomicU32 = AtomicU32::new(FILTER_SAVED_MS);

pub struct WinBridge {
    overlay: overlay::OverlayHandle,
    optimizer: optimize::OptimizerHandle,
    speed: speed::SpeedCtl,
}

impl PlatformBridge for WinBridge {
    fn apply_speed(&mut self, optimize: bool, shared: &Arc<Mutex<Shared>>) -> SpeedStatus {
        self.speed.apply(optimize, shared)
    }

    fn set_optimizer(&mut self, game: &str, settings: GameOptimizerSettings) {
        self.optimizer.set(game, settings);
    }

    fn restore_pending(&mut self, record: OptimizerPendingRestore) {
        self.optimizer.restore_pending(record);
    }

    fn scan_games(&mut self) {
        self.optimizer.scan();
    }

    fn set_manual_games(&mut self, games: Vec<noraway_core::games::ManualGame>) {
        self.optimizer.set_manual(games);
    }

    fn restore_everything(&mut self) {
        self.optimizer.restore_everything();
    }

    fn reset_stats(&mut self) {
        rawin::reset_stats();
        gamepad::reset_stats();
    }

    fn reset_tests(&mut self) {
        rawin::reset_polling();
    }

    fn shutdown(&mut self) {
        self.optimizer.shutdown();
        rawin::stop();
        self.speed.restore();
        self.overlay.set_overlay(false, &default_custom_crosshair(), 0);
    }
}

pub fn start_runtime() -> Runtime {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let (tx, rx) = channel::<Command>();

    rawin::spawn(shared.clone(), tx.clone());
    gamepad::spawn(shared.clone());

    let overlay_handle = overlay::spawn_thread();
    let optimizer = optimize::spawn(shared.clone());

    let bridge = Box::new(WinBridge {
        overlay: overlay_handle.clone(),
        optimizer,
        speed: speed::SpeedCtl::new(),
    });

    let shared_engine = shared.clone();
    thread::Builder::new()
        .name("noraway-engine".to_string())
        .spawn(move || {
            engine_loop(bridge, shared_engine, rx);
        })
        .expect("noraway engine thread");

    make_runtime(shared, tx, Box::new(overlay_handle))
}
