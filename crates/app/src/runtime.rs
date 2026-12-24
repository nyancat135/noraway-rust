//! Runtime bridge between the GPUI user interface and the platform layer.
//!
//! The UI sends `Command`s to a background engine thread and reads a `Shared`
//! snapshot about 25 times per second. The engine thread owns the optimizer
//! watcher and the input and overlay threads of the platform.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use noraway_core::clock::{Clock, RealClock};
use noraway_core::crosshair::active_crosshair_config;
use noraway_core::device_tests::{ClickProbe, ClickTest};
use noraway_core::keymap::{key_name_to_vk, overlay_key_valid, vk_to_key_name};
use noraway_core::optimizer::{empty_optimizer_status, normalize_plan_guid};
use noraway_core::types::*;

// ---------- snapshots the UI reads ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    RawInput,
    None,
}

impl InputSource {
    pub fn is_raw(self) -> bool {
        self == InputSource::RawInput
    }
}

#[derive(Clone, Debug)]
pub struct MonitorSnapshot {
    pub source: InputSource,
    pub mouse: RateStat,
    pub keyboard: RateStat,
    pub devices: Vec<InputDevice>,
    pub helper_connected: bool,
    pub helper_version: Option<String>,
    pub helper_error: Option<String>,
    /// Measured mouse report rate from Raw Input gaps (Windows only).
    pub mouse_polling_hz: Option<f32>,
    pub mouse_polling_samples: u64,
}

impl Default for MonitorSnapshot {
    fn default() -> Self {
        Self {
            source: InputSource::None,
            mouse: RateStat::default(),
            keyboard: RateStat::default(),
            devices: Vec::new(),
            helper_connected: false,
            helper_version: None,
            helper_error: Some("Input monitor not started".to_string()),
            mouse_polling_hz: None,
            mouse_polling_samples: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadFamilyStat {
    pub connected: bool,
    pub rate: f32,
    pub avg_gap_ms: Option<f64>,
    pub peak: u32,
    pub total: u64,
    pub last_event_at: Option<f64>,
}

/// Live values of the first connected controller (XInput on Windows).
#[derive(Clone, Debug, PartialEq)]
pub struct PadLive {
    pub name: String,
    /// Buttons held right now.
    pub buttons: Vec<PadButton>,
    /// Sticks in -1.0..1.0 (Y: up is negative, like XInput).
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    /// Triggers in 0.0..1.0.
    pub left_trigger: f32,
    pub right_trigger: f32,
    /// Battery text, empty when it could not be read.
    pub battery: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GamepadsState {
    pub supported: bool,
    pub pads: Vec<String>,
    pub xbox: PadFamilyStat,
    pub playstation: PadFamilyStat,
    pub pad: Option<PadLive>,
}

/// Everything the UI shows that comes from a background thread.
pub struct Shared {
    pub monitor: MonitorSnapshot,
    pub speed: SpeedStatus,
    /// Per-game optimizer status, keyed by game key (catalog games and installed games).
    pub optimizer: BTreeMap<String, OptimizerStatus>,
    /// Crash-recovery records of active boosts, keyed by game key.
    pub pending: BTreeMap<String, OptimizerPendingRestore>,
    /// Live values of the system-level optimizer actions (helpers, trim, power, network).
    pub system: OptimizerSystemStatus,
    /// Games known to the optimizer: the catalog plus games found installed on this PC.
    pub games: Vec<GameInfo>,
    pub gamepads: GamepadsState,
    /// Keys of the games that run right now (Windows process scan), catalog order.
    pub running_games: Vec<String>,
    /// Double-click test numbers of the left mouse button.
    pub click_test: ClickTest,
    /// Goes up by one each time the overlay show/hide key is pressed.
    pub overlay_toggle_seq: u64,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            monitor: MonitorSnapshot::default(),
            speed: SpeedStatus::default(),
            optimizer: noraway_core::games::catalog_game_infos()
                .into_iter()
                .map(|g| {
                    let status = empty_optimizer_status(&g.key, &g.name, &GameOptimizerSettings::default());
                    (g.key, status)
                })
                .collect(),
            pending: BTreeMap::new(),
            system: OptimizerSystemStatus::default(),
            games: noraway_core::games::catalog_game_infos(),
            gamepads: GamepadsState::default(),
            running_games: Vec::new(),
            click_test: ClickTest::default(),
            overlay_toggle_seq: 0,
        }
    }
}

// ---------- commands to the engine thread ----------

#[derive(Clone, Debug)]
pub enum InputEvent {
    Key { vk: u32, down: bool },
    Mouse { name: String, down: bool },
}

#[derive(Clone, Debug)]
pub enum Command {
    /// Choose the key that hides and shows the crosshair overlay (empty = off).
    SetOverlayKey(String),
    Input(InputEvent),
    SetSpeed(bool),
    ResetStats,
    /// Clear the mouse device tests (polling rate and double-click test).
    ResetDeviceTests,
    /// Set the optimizer switches for one game key.
    SetOptimizer(String, GameOptimizerSettings),
    RestorePending(OptimizerPendingRestore),
    /// Read the installed games again (Steam and Epic libraries, common folders).
    ScanGames,
    /// Replace the list of games added by hand (name, exe and folder).
    SetManualGames(Vec<noraway_core::games::ManualGame>),
    /// Put every optimizer change back now and pause until the game closes or a switch changes.
    RestoreEverything,
    Shutdown,
}

// ---------- platform hooks ----------

/// The operations the engine thread needs from the operating system.
pub trait PlatformBridge: Send {
    /// Apply or revert the app-side speed profile and return what is true now.
    fn apply_speed(&mut self, optimize: bool, shared: &Arc<Mutex<Shared>>) -> SpeedStatus;
    /// Forward optimizer settings for one game key.
    fn set_optimizer(&mut self, game: &str, settings: GameOptimizerSettings);
    /// Undo boosts left over from a crash.
    fn restore_pending(&mut self, record: OptimizerPendingRestore);
    /// Scan for installed games again. Only Windows can do this.
    fn scan_games(&mut self) {}
    /// Take the games added by hand on the Optimizer screen.
    fn set_manual_games(&mut self, _games: Vec<noraway_core::games::ManualGame>) {}
    /// Put every optimizer change back now and pause the optimizer.
    fn restore_everything(&mut self) {}
    /// Reset the live counters.
    fn reset_stats(&mut self);
    /// Reset the mouse device tests (the polling rate probe).
    fn reset_tests(&mut self);
    /// Put everything back before the app exits.
    fn shutdown(&mut self);
}

/// Control of the crosshair overlay window.
pub trait OverlayControl: Send {
    /// `monitor`: 0 = primary screen, 1 = second screen, ...
    fn set_overlay(&self, enabled: bool, config: &CrosshairConfig, monitor: u32);
}

/// Handle owned by the UI.
pub struct Runtime {
    pub shared: Arc<Mutex<Shared>>,
    pub tx: Sender<Command>,
    overlay: Box<dyn OverlayControl>,
    last_overlay: Mutex<(bool, Option<CrosshairConfig>, u32)>,
}

impl Runtime {
    pub fn start() -> Runtime {
        crate::platform::start_runtime()
    }

    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }

    pub fn snapshot(&self) -> Shared {
        match self.shared.lock() {
            Ok(s) => Shared {
                monitor: s.monitor.clone(),
                speed: s.speed.clone(),
                optimizer: s.optimizer.clone(),
                pending: s.pending.clone(),
                system: s.system.clone(),
                games: s.games.clone(),
                gamepads: s.gamepads.clone(),
                running_games: s.running_games.clone(),
                click_test: s.click_test.clone(),
                overlay_toggle_seq: s.overlay_toggle_seq,
            },
            Err(p) => Shared {
                monitor: p.into_inner().monitor.clone(),
                ..Shared::default()
            },
        }
    }

    /// Push the crosshair to the overlay window. Does nothing when nothing changed.
    pub fn set_overlay(&self, enabled: bool, cfg: &CrosshairConfig, monitor: u32) {
        if let Ok(mut last) = self.last_overlay.lock() {
            if last.0 == enabled && last.1.as_ref() == Some(cfg) && last.2 == monitor {
                return;
            }
            *last = (enabled, Some(cfg.clone()), monitor);
        }
        self.overlay.set_overlay(enabled, cfg, monitor);
    }
}

fn new_runtime(shared: Arc<Mutex<Shared>>, tx: Sender<Command>, overlay: Box<dyn OverlayControl>) -> Runtime {
    Runtime {
        shared,
        tx,
        overlay,
        last_overlay: Mutex::new((false, None, 0)),
    }
}

/// Used by the platform layer to build a `Runtime`.
pub fn make_runtime(shared: Arc<Mutex<Shared>>, tx: Sender<Command>, overlay: Box<dyn OverlayControl>) -> Runtime {
    new_runtime(shared, tx, overlay)
}

// ---------- engine thread ----------

struct EngineState {
    bridge: Box<dyn PlatformBridge>,
    shared: Arc<Mutex<Shared>>,
    clock: RealClock,
    overlay_key_vk: Option<u32>,
    click_probe: ClickProbe,
}

impl EngineState {
    fn handle_input(&mut self, ev: InputEvent) {
        let now = self.clock.now_ms();
        match ev {
            InputEvent::Key { vk, down } => {
                if !down {
                    return;
                }
                // Global show/hide for the crosshair overlay. The UI flips the switch on its next poll.
                if self.overlay_key_vk == Some(vk) && crate::platform::overlay_supported() {
                    if let Ok(mut s) = self.shared.lock() {
                        s.overlay_toggle_seq = s.overlay_toggle_seq.wrapping_add(1);
                    }
                }
                let _ = vk_to_key_name(vk);
            }
            InputEvent::Mouse { name, down } => {
                // Double-click test: every real left button event.
                if name == "left" {
                    self.click_probe.note(down, now);
                    if let Ok(mut s) = self.shared.lock() {
                        s.click_test = self.click_probe.snapshot();
                    }
                }
            }
        }
    }

    fn handle_command(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::SetOverlayKey(name) => {
                self.overlay_key_vk = if overlay_key_valid(&name) {
                    key_name_to_vk(&name)
                } else {
                    None
                };
            }
            Command::Input(ev) => self.handle_input(ev),
            Command::SetSpeed(on) => {
                let status = self.bridge.apply_speed(on, &self.shared);
                if let Ok(mut s) = self.shared.lock() {
                    s.speed = status;
                }
            }
            Command::ResetStats => self.bridge.reset_stats(),
            Command::ResetDeviceTests => {
                self.click_probe.reset();
                if let Ok(mut s) = self.shared.lock() {
                    s.click_test = ClickTest::default();
                }
                self.bridge.reset_tests();
            }
            Command::SetOptimizer(game, settings) => {
                self.bridge.set_optimizer(&game, settings);
            }
            Command::RestorePending(record) => {
                self.bridge.restore_pending(record);
            }
            Command::ScanGames => {
                self.bridge.scan_games();
            }
            Command::SetManualGames(games) => {
                self.bridge.set_manual_games(games);
            }
            Command::RestoreEverything => {
                self.bridge.restore_everything();
            }
            Command::Shutdown => {
                self.bridge.shutdown();
                return false;
            }
        }
        true
    }
}

/// Body of the engine thread. Runs until `Command::Shutdown` or a closed channel.
pub fn engine_loop(bridge: Box<dyn PlatformBridge>, shared: Arc<Mutex<Shared>>, rx: Receiver<Command>) {
    let mut st = EngineState {
        bridge,
        shared,
        clock: RealClock::new(),
        overlay_key_vk: None,
        click_probe: ClickProbe::default(),
    };
    loop {
        let first = rx.recv_timeout(Duration::from_millis(40));
        match first {
            Ok(cmd) => {
                if !st.handle_command(cmd) {
                    break;
                }
                // Drain the queue so a burst of input events is handled at once.
                let mut n = 0;
                loop {
                    match rx.try_recv() {
                        Ok(cmd) => {
                            if !st.handle_command(cmd) {
                                return;
                            }
                            n += 1;
                            if n >= 64 {
                                break;
                            }
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => return,
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// Push the crosshair overlay state from a state snapshot. Helper for the UI.
pub fn push_overlay_from_state(rt: &Runtime, state: &PersistedState) {
    rt.set_overlay(
        state.crosshair.enabled,
        &active_crosshair_config(&state.crosshair),
        state.crosshair.overlay_monitor,
    );
}

/// Normalize a plan GUID string from a state record before restoring it.
pub fn pending_plan_is_valid(record: &OptimizerPendingRestore) -> bool {
    record.power_plan_changed && normalize_plan_guid(&record.original_power_plan).len() == 32
}
