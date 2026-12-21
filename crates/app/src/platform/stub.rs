//! Non-Windows stub. It runs the macro engine with a sink that only records
//! actions, so the UI can be looked at and edited, but nothing reaches the OS.

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;

use noraway_core::engine::EmittedAction;
use noraway_core::types::*;

use crate::runtime::{
    Command, OverlayControl, PlatformBridge, Runtime, Shared, engine_loop, make_runtime,
};

struct StubOverlay;

impl OverlayControl for StubOverlay {
    fn set_overlay(&self, _enabled: bool, _config: &CrosshairConfig) {}
}

struct StubBridge {
    speed: SpeedStatus,
}

impl PlatformBridge for StubBridge {
    fn send_action(&mut self, action: &EmittedAction) {
        eprintln!("[stub] would send {action:?}");
    }

    fn apply_speed(&mut self, optimize: bool, _shared: &Arc<Mutex<Shared>>) -> SpeedStatus {
        // Be honest: the timer, priority and filter settings are Windows only.
        self.speed = SpeedStatus {
            optimized: optimize,
            applied: false,
            timer_period_ms: None,
            timer_resolution_ms: None,
            priority: if optimize { "High".to_string() } else { "Normal".to_string() },
            filter_ms: if optimize { FILTER_OPTIMIZED_MS } else { FILTER_SAVED_MS },
            note: "Windows only. Nothing was applied on this system.".to_string(),
        };
        self.speed.clone()
    }

    fn set_optimizer(&mut self, _game: OptimizerGameId, _settings: GameOptimizerSettings) {}

    fn restore_pending(&mut self, _record: OptimizerPendingRestore) {}

    fn reset_stats(&mut self) {}

    fn shutdown(&mut self) {}
}

pub fn start_runtime() -> Runtime {
    let shared = Arc::new(Mutex::new(Shared::default()));
    {
        let mut s = shared.lock().unwrap();
        s.monitor.helper_error = Some("Raw Input needs Windows. Live numbers stay empty here.".to_string());
    }
    let (tx, rx) = channel();
    let shared_thread = shared.clone();
    thread::spawn(move || {
        let bridge = Box::new(StubBridge { speed: SpeedStatus::default() });
        engine_loop(bridge, shared_thread, rx);
    });
    let _ = Command::ResetStats;
    make_runtime(shared, tx, Box::new(StubOverlay))
}
