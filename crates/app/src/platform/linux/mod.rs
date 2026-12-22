//! Linux platform layer for Noraway.
//!
//! What is real on Linux:
//! * macro playback through a virtual keyboard + mouse device (`/dev/uinput`),
//!   including the Drag edit hold: keys stay down while the trigger is held and
//!   go up when it is released,
//! * input monitor and triggers from `/dev/input/event*` (evdev): live rates,
//!   mouse and keyboard triggers, F10 stop, device names from sysfs,
//! * gamepad buttons and D-pad from the kernel input devices,
//! * process priority for "Optimize" (`setpriority`).
//!
//! What stays Windows only and says so on screen:
//! * the live crosshair overlay window over other apps,
//! * the 1 ms timer period and the game process optimizer (Windows priority
//!   classes, I/O and memory priority, power plan).

pub mod evdev;
pub mod input;
pub mod overlay;
pub mod speed;

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;

use noraway_core::engine::EmittedAction;
use noraway_core::optimizer::{OptimizerStatusInput, build_optimizer_status};
use noraway_core::types::*;

use crate::runtime::{Command, PlatformBridge, Runtime, Shared, engine_loop, make_runtime};

pub struct LinuxBridge {
    speed: speed::SpeedCtl,
    shared: Arc<Mutex<Shared>>,
}

impl PlatformBridge for LinuxBridge {
    fn send_action(&mut self, action: &EmittedAction) {
        input::send_action(action);
    }

    fn apply_speed(&mut self, optimize: bool, shared: &Arc<Mutex<Shared>>) -> SpeedStatus {
        self.speed.apply(optimize, shared)
    }

    fn set_optimizer(&mut self, game: OptimizerGameId, settings: GameOptimizerSettings) {
        let note = if settings.enabled {
            "The game optimizer is Windows only. On Linux nothing is changed for other processes."
        } else {
            "Off. Noraway watches nothing and changes no priority."
        };
        let status = build_optimizer_status(OptimizerStatusInput {
            game_id: game,
            settings,
            phase: OptimizerPhase::Off,
            game: None,
            noraway_priority: None,
            admin_required: false,
            error_code: None,
            note: Some(note.to_string()),
        });
        if let Ok(mut s) = self.shared.lock() {
            s.optimizer[game.index()] = status;
            s.pending[game.index()] = None;
        }
    }

    fn restore_pending(&mut self, _record: OptimizerPendingRestore) {}

    fn reset_stats(&mut self) {
        evdev::reset_stats();
    }

    fn shutdown(&mut self) {
        self.speed.restore();
    }
}

pub fn start_runtime() -> Runtime {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let (tx, rx) = channel::<Command>();

    evdev::spawn(shared.clone(), tx.clone());
    // Create the virtual input device now so /dev/uinput errors show up early.
    input::init();

    let bridge = Box::new(LinuxBridge {
        speed: speed::SpeedCtl::new(),
        shared: shared.clone(),
    });

    let shared_engine = shared.clone();
    thread::spawn(move || {
        engine_loop(bridge, shared_engine, rx);
    });

    make_runtime(shared, tx, Box::new(overlay::OverlayHandle))
}
