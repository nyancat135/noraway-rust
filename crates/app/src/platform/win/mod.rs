//! Windows platform layer for Noraway.
//!
//! Everything here is native Rust against the Win32 API (crate `windows`):
//! no helper executable, no Node, no native addon.

pub mod autostart;
pub mod gamepad;
pub mod input;
pub mod optimize;
pub mod overlay;
pub mod rawin;
pub mod speed;
pub mod tray;

use std::sync::atomic::AtomicU32;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;

use noraway_core::engine::EmittedAction;
use noraway_core::types::*;

use crate::runtime::{
    Command, OverlayControl, PlatformBridge, Runtime, Shared, engine_loop, make_runtime,
};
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
    fn send_action(&mut self, action: &EmittedAction) {
        input::send_action(action);
    }

    fn apply_speed(&mut self, optimize: bool, shared: &Arc<Mutex<Shared>>) -> SpeedStatus {
        self.speed.apply(optimize, shared)
    }

    fn set_optimizer(&mut self, game: OptimizerGameId, settings: GameOptimizerSettings) {
        self.optimizer.set(game, settings);
    }

    fn restore_pending(&mut self, record: OptimizerPendingRestore) {
        self.optimizer.restore_pending(record);
    }

    fn reset_stats(&mut self) {
        rawin::reset_stats();
        gamepad::reset_stats();
    }

    fn shutdown(&mut self) {
        self.optimizer.shutdown();
        self.speed.restore();
        self.overlay.set_overlay(false, &default_custom_crosshair());
    }
}

pub fn start_runtime() -> Runtime {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let (tx, rx) = channel::<Command>();

    rawin::spawn(shared.clone(), tx.clone());
    gamepad::spawn(shared.clone(), tx.clone());

    let overlay_handle = overlay::spawn_thread();
    let optimizer = optimize::spawn(shared.clone());

    let bridge = Box::new(WinBridge {
        overlay: overlay_handle.clone(),
        optimizer,
        speed: speed::SpeedCtl::new(),
    });

    let shared_engine = shared.clone();
    thread::spawn(move || {
        engine_loop(bridge, shared_engine, rx);
    });

    make_runtime(shared, tx, Box::new(overlay_handle))
}
