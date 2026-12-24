//! Non-Windows stub. It runs the engine thread with a bridge that changes
//! nothing in the OS, so the UI can be looked at.

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;

use noraway_core::types::*;

use crate::runtime::{Command, OverlayControl, PlatformBridge, Runtime, Shared, engine_loop, make_runtime};

struct StubOverlay;

impl OverlayControl for StubOverlay {
    fn set_overlay(&self, _enabled: bool, _config: &CrosshairConfig, _monitor: u32) {}
}

struct StubBridge {
    shared: Arc<Mutex<Shared>>,
}

impl PlatformBridge for StubBridge {
    fn apply_speed(&mut self, optimize: bool, _shared: &Arc<Mutex<Shared>>) -> SpeedStatus {
        // Be honest: the timer, priority and filter settings are Windows only.
        SpeedStatus {
            optimized: optimize,
            applied: false,
            timer_period_ms: None,
            timer_resolution_ms: None,
            priority: if optimize { "High".to_string() } else { "Normal".to_string() },
            filter_ms: if optimize { FILTER_OPTIMIZED_MS } else { FILTER_SAVED_MS },
            note: "Windows only. Nothing was applied on this system.".to_string(),
        }
    }

    fn set_optimizer(&mut self, _game: &str, _settings: GameOptimizerSettings) {}

    fn restore_pending(&mut self, _record: OptimizerPendingRestore) {}

    fn set_manual_games(&mut self, games: Vec<noraway_core::games::ManualGame>) {
        let (infos, _) = noraway_core::games::build_library(&[], &games);
        if let Ok(mut s) = self.shared.lock() {
            s.games = infos;
        }
    }

    fn reset_stats(&mut self) {}

    fn reset_tests(&mut self) {}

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
    let shared_bridge = shared.clone();
    thread::spawn(move || {
        let bridge = Box::new(StubBridge { shared: shared_bridge });
        engine_loop(bridge, shared_thread, rx);
    });
    let _ = Command::ResetStats;
    make_runtime(shared, tx, Box::new(StubOverlay))
}
