//! Runtime bridge between the GPUI user interface and the platform layer.
//!
//! The UI sends `Command`s to a background engine thread and reads a `Shared`
//! snapshot about 25 times per second. The engine thread owns the `MacroHost`
//! (it has real-time work to do), the optimizer watcher, and the input and
//! overlay threads of the platform.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use noraway_core::crosshair::active_crosshair_config;
use noraway_core::engine::{Clock, EmittedAction, RealClock};
use noraway_core::format::mouse_to_trigger;
use noraway_core::host::{ActionSink, HostConfig, HostStatus, MacroHost};
use noraway_core::keymap::{STOP_KEY, key_name_to_vk, toggle_key_valid, vk_to_key_name};
use noraway_core::optimizer::{empty_optimizer_status, normalize_plan_guid};
use noraway_core::recorder::{RECORD_MAX_MS, RECORD_MAX_STEPS, RecordedInput, RecordedStep};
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GamepadsState {
    pub supported: bool,
    pub pads: Vec<String>,
    pub xbox: PadFamilyStat,
    pub playstation: PadFamilyStat,
}

/// Everything the UI shows that comes from a background thread.
pub struct Shared {
    pub host: HostStatus,
    pub monitor: MonitorSnapshot,
    pub speed: SpeedStatus,
    pub optimizer: [OptimizerStatus; 5],
    pub pending: [Option<OptimizerPendingRestore>; 5],
    pub gamepads: GamepadsState,
    /// Controller button chosen while "Set trigger" is waiting.
    pub pad_capture: bool,
    pub pad_capture_seq: u64,
    pub pad_capture_hit: Option<(u64, PadButton, bool)>,
    /// Trigger captured while the Bindings screen waits for a key or mouse button.
    /// (seq, trigger, cancelled)
    pub capture_hit: Option<(u64, Option<PresetTrigger>)>,
    /// True while the macro recorder listens for key and mouse steps.
    pub recording: bool,
    /// Steps recorded so far in the current recording.
    pub record_steps: usize,
    /// Finished recording: (seq, steps). The UI turns it into a new sequence.
    pub record_hit: Option<(u64, Vec<RecordedStep>)>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            host: HostStatus::default(),
            monitor: MonitorSnapshot::default(),
            speed: SpeedStatus::default(),
            optimizer: std::array::from_fn(|i| {
                let game = OptimizerGameId::ALL[i];
                let settings = if game == OptimizerGameId::RocketLeague {
                    GameOptimizerSettings::from(&RocketLeagueOptimizerSettings::default())
                } else {
                    GameOptimizerSettings::from(&FortniteOptimizerSettings::default())
                };
                empty_optimizer_status(game, &settings)
            }),
            pending: std::array::from_fn(|_| None),
            gamepads: GamepadsState::default(),
            recording: false,
            record_steps: 0,
            record_hit: None,
            pad_capture: false,
            pad_capture_seq: 0,
            pad_capture_hit: None,
            capture_hit: None,
        }
    }
}

// ---------- commands to the engine thread ----------

#[derive(Clone, Debug)]
pub enum InputEvent {
    Key { vk: u32, down: bool },
    Mouse { name: String, down: bool },
    Wheel { up: bool },
    Pad { button: PadButton, down: bool },
}

#[derive(Clone, Debug)]
pub enum Command {
    Sync(HostConfig),
    SetEnabled(bool),
    SetCapture(bool),
    /// Choose the key that turns macros on and off (empty = no toggle key).
    SetToggleKey(String),
    /// Start or stop the macro recorder.
    StartRecording,
    StopRecording,
    TestPreset(String),
    StartSelected,
    StopAll(String),
    Input(InputEvent),
    SetSpeed(bool),
    ResetStats,
    SetOptimizer(OptimizerGameId, GameOptimizerSettings),
    RestorePending(OptimizerPendingRestore),
    Shutdown,
}

// ---------- platform hooks ----------

/// The operations the engine thread needs from the operating system.
pub trait PlatformBridge: Send {
    /// Send one macro action to the OS (SendInput on Windows).
    fn send_action(&mut self, action: &EmittedAction);
    /// Apply or revert the app-side speed profile and return what is true now.
    fn apply_speed(&mut self, optimize: bool, shared: &Arc<Mutex<Shared>>) -> SpeedStatus;
    /// Forward optimizer settings for one game.
    fn set_optimizer(&mut self, game: OptimizerGameId, settings: GameOptimizerSettings);
    /// Undo boosts left over from a crash.
    fn restore_pending(&mut self, record: OptimizerPendingRestore);
    /// Reset the live counters.
    fn reset_stats(&mut self);
    /// Put everything back before the app exits.
    fn shutdown(&mut self);
}

/// Control of the crosshair overlay window.
pub trait OverlayControl: Send {
    fn set_overlay(&self, enabled: bool, config: &CrosshairConfig);
}

/// Handle owned by the UI.
pub struct Runtime {
    pub shared: Arc<Mutex<Shared>>,
    pub tx: Sender<Command>,
    overlay: Box<dyn OverlayControl>,
    last_overlay: Mutex<(bool, Option<CrosshairConfig>)>,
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
                host: s.host.clone(),
                monitor: s.monitor.clone(),
                speed: s.speed.clone(),
                optimizer: s.optimizer.clone(),
                pending: s.pending.clone(),
                gamepads: s.gamepads.clone(),
                pad_capture: s.pad_capture,
                pad_capture_seq: s.pad_capture_seq,
                pad_capture_hit: s.pad_capture_hit.clone(),
                capture_hit: s.capture_hit.clone(),
                recording: s.recording,
                record_steps: s.record_steps,
                record_hit: s.record_hit.clone(),
            },
            Err(p) => Shared {
                host: p.into_inner().host.clone(),
                ..Shared::default()
            },
        }
    }

    /// Push the crosshair to the overlay window. Does nothing when nothing changed.
    pub fn set_overlay(&self, enabled: bool, cfg: &CrosshairConfig) {
        if let Ok(mut last) = self.last_overlay.lock() {
            if last.0 == enabled && last.1.as_ref() == Some(cfg) {
                return;
            }
            *last = (enabled, Some(cfg.clone()));
        }
        self.overlay.set_overlay(enabled, cfg);
    }
}

fn new_runtime(shared: Arc<Mutex<Shared>>, tx: Sender<Command>, overlay: Box<dyn OverlayControl>) -> Runtime {
    Runtime {
        shared,
        tx,
        overlay,
        last_overlay: Mutex::new((false, None)),
    }
}

/// Used by the platform layer to build a `Runtime`.
pub fn make_runtime(shared: Arc<Mutex<Shared>>, tx: Sender<Command>, overlay: Box<dyn OverlayControl>) -> Runtime {
    new_runtime(shared, tx, overlay)
}

// ---------- engine thread ----------

struct BridgeSink(Rc<RefCell<Box<dyn PlatformBridge>>>);

impl ActionSink for BridgeSink {
    fn send(&mut self, action: &EmittedAction) {
        self.0.borrow_mut().send_action(action);
    }
}

struct EngineState {
    host: MacroHost<BridgeSink, RealClock>,
    bridge: Rc<RefCell<Box<dyn PlatformBridge>>>,
    shared: Arc<Mutex<Shared>>,
    clock: RealClock,
    capture_active: bool,
    capture_armed_after: f64,
    capture_seq: u64,
    capture_pad: bool,
    toggle_key_vk: Option<u32>,
    recording: bool,
    recording_armed_after: f64,
    record_start: f64,
    record_steps: Vec<RecordedStep>,
    record_seq: u64,
    /// Last snapshot written to `Shared`, so an unchanged status does not
    /// lock the shared mutex on every mouse event.
    last_published: Option<HostStatus>,
    last_publish_ms: f64,
}

impl EngineState {
    fn publish(&mut self) {
        let status = self.host.status();
        if self.last_published.as_ref() == Some(&status) {
            let now = self.clock.now_ms();
            if now - self.last_publish_ms < 250.0 {
                return;
            }
        }
        self.last_publish_ms = self.clock.now_ms();
        self.last_published = Some(status.clone());
        if let Ok(mut s) = self.shared.lock() {
            s.host = status;
        }
    }

    fn finish_capture(&mut self, trigger: Option<PresetTrigger>) {
        self.capture_active = false;
        self.capture_seq += 1;
        self.host.set_capture(false);
        if let Ok(mut s) = self.shared.lock() {
            s.capture_hit = Some((self.capture_seq, trigger));
        }
    }

    fn record_step(&mut self, input: RecordedInput) {
        let now = self.clock.now_ms();
        let at = ((now - self.record_start).max(0.0).round() as u32).min(RECORD_MAX_MS);
        self.record_steps.push(RecordedStep { at_ms: at, input });
        if let Ok(mut s) = self.shared.lock() {
            s.record_steps = self.record_steps.len();
        }
    }

    fn check_recording_limits(&mut self, now: f64) {
        if self.record_steps.len() >= RECORD_MAX_STEPS || now - self.record_start >= RECORD_MAX_MS as f64 {
            self.finish_recording();
        }
    }

    /// End the recording and hand the steps to the UI.
    fn finish_recording(&mut self) {
        if !self.recording {
            return;
        }
        self.recording = false;
        self.record_seq += 1;
        let steps = std::mem::take(&mut self.record_steps);
        if let Ok(mut s) = self.shared.lock() {
            s.recording = false;
            s.record_steps = 0;
            s.record_hit = Some((self.record_seq, steps));
        }
    }

    /// Drop the recording (Escape) without using it.
    fn cancel_recording(&mut self) {
        if !self.recording {
            return;
        }
        self.recording = false;
        self.record_steps.clear();
        if let Ok(mut s) = self.shared.lock() {
            s.recording = false;
            s.record_steps = 0;
        }
    }

    fn handle_input(&mut self, ev: InputEvent) {
        let now = self.clock.now_ms();
        match ev {
            InputEvent::Key { vk, down } => {
                let Some(name) = vk_to_key_name(vk) else {
                    return;
                };
                if name == STOP_KEY && down {
                    // Global emergency stop. Works even while choosing a trigger key.
                    self.host.stop_all("Stopped (F10).");
                    if self.capture_active {
                        self.finish_capture(None);
                    }
                    if self.recording {
                        self.finish_recording();
                    }
                    return;
                }
                if self.capture_active {
                    if down {
                        if vk == 0x1b {
                            self.finish_capture(None);
                        } else {
                            self.finish_capture(Some(PresetTrigger::key(name)));
                        }
                    }
                    return;
                }
                if self.recording {
                    // While recording, steps are only written down: no macro runs.
                    if now >= self.recording_armed_after {
                        if vk == 0x1b && down {
                            self.cancel_recording();
                            return;
                        }
                        self.record_step(RecordedInput::Key { key: name.to_string(), down });
                        self.check_recording_limits(now);
                    }
                    return;
                }
                if down && self.toggle_key_vk == Some(vk) {
                    let enabled = self.host.status().enabled;
                    self.host.set_enabled(!enabled);
                    return;
                }
                self.host.handle_key(name, down);
            }
            InputEvent::Mouse { name, down } => {
                let trigger = match name.as_str() {
                    "left" => Some((MacroMouseButton::Left, "LeftClick")),
                    "right" => Some((MacroMouseButton::Right, "RightClick")),
                    "middle" => Some((MacroMouseButton::Middle, "MiddleClick")),
                    "x1" => Some((MacroMouseButton::X1, "Mouse4")),
                    "x2" => Some((MacroMouseButton::X2, "Mouse5")),
                    _ => None,
                };
                let Some((button, trigger_name)) = trigger else {
                    return;
                };
                debug_assert_eq!(mouse_to_trigger(button), trigger_name);
                if self.capture_active {
                    if down && now >= self.capture_armed_after {
                        self.finish_capture(Some(PresetTrigger::mouse(trigger_name)));
                    }
                    return;
                }
                if self.recording {
                    if now >= self.recording_armed_after {
                        self.record_step(RecordedInput::Mouse { button, down });
                        self.check_recording_limits(now);
                    }
                    return;
                }
                self.host.handle_mouse(trigger_name, down);
            }
            InputEvent::Wheel { up } => {
                let trigger_name = if up { "WheelUp" } else { "WheelDown" };
                if self.recording {
                    if now >= self.recording_armed_after {
                        let button = if up { MacroMouseButton::WheelUp } else { MacroMouseButton::WheelDown };
                        self.record_step(RecordedInput::Mouse { button, down: true });
                        self.record_step(RecordedInput::Mouse { button, down: false });
                        self.check_recording_limits(now);
                    }
                    return;
                }
                if self.capture_active {
                    if now >= self.capture_armed_after {
                        self.finish_capture(Some(PresetTrigger::mouse(trigger_name)));
                    }
                    return;
                }
                self.host.handle_mouse(trigger_name, true);
                self.host.handle_mouse(trigger_name, false);
            }
            InputEvent::Pad { button, down } => {
                if self.recording {
                    return;
                }
                // Controller button chosen with "Set trigger" on the controller screen.
                let capture_pad = self.shared.lock().map(|s| s.pad_capture).unwrap_or(false);
                if capture_pad {
                    if down {
                        self.capture_pad = !self.capture_pad;
                        if let Ok(mut s) = self.shared.lock() {
                            s.pad_capture_seq += 1;
                            s.pad_capture_hit = Some((s.pad_capture_seq, button, true));
                        }
                    }
                    return;
                }
                self.capture_pad = false;
                self.host.handle_pad(button, down);
            }
        }
    }

    fn handle_command(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Sync(cfg) => self.host.sync(cfg),
            Command::SetEnabled(v) => self.host.set_enabled(v),
            Command::SetCapture(on) => {
                self.capture_active = on;
                if on {
                    self.capture_armed_after = self.clock.now_ms() + 350.0;
                }
                self.host.set_capture(on);
            }
            Command::SetToggleKey(name) => {
                self.toggle_key_vk = if toggle_key_valid(&name) { key_name_to_vk(&name) } else { None };
            }
            Command::StartRecording => {
                let now = self.clock.now_ms();
                self.recording = true;
                self.recording_armed_after = now + 300.0;
                self.record_start = self.recording_armed_after;
                self.record_steps.clear();
                if let Ok(mut s) = self.shared.lock() {
                    s.recording = true;
                    s.record_steps = 0;
                }
            }
            Command::StopRecording => self.finish_recording(),
            Command::TestPreset(id) => self.host.test_preset(&id),
            Command::StartSelected => {
                self.host.start_selected();
            }
            Command::StopAll(reason) => self.host.stop_all(&reason),
            Command::Input(ev) => self.handle_input(ev),
            Command::SetSpeed(on) => {
                let status = self.bridge.borrow_mut().apply_speed(on, &self.shared);
                if let Ok(mut s) = self.shared.lock() {
                    s.speed = status;
                }
            }
            Command::ResetStats => self.bridge.borrow_mut().reset_stats(),
            Command::SetOptimizer(game, settings) => {
                self.bridge.borrow_mut().set_optimizer(game, settings);
            }
            Command::RestorePending(record) => {
                self.bridge.borrow_mut().restore_pending(record);
            }
            Command::Shutdown => {
                self.host.stop_all("Noraway is closing.");
                self.bridge.borrow_mut().shutdown();
                self.publish();
                return false;
            }
        }
        true
    }
}

/// Body of the engine thread. Runs until `Command::Shutdown` or a closed channel.
pub fn engine_loop(bridge: Box<dyn PlatformBridge>, shared: Arc<Mutex<Shared>>, rx: Receiver<Command>) {
    let bridge = Rc::new(RefCell::new(bridge));
    let clock = RealClock::new();
    let host = MacroHost::new(BridgeSink(bridge.clone()), RealClock::new());
    let mut st = EngineState {
        host,
        bridge,
        shared,
        clock,
        capture_active: false,
        capture_armed_after: 0.0,
        capture_seq: 0,
        capture_pad: false,
        toggle_key_vk: None,
        recording: false,
        recording_armed_after: 0.0,
        record_start: 0.0,
        record_steps: Vec::new(),
        record_seq: 0,
        last_published: None,
        last_publish_ms: 0.0,
    };
    loop {
        st.publish();
        let now = st.clock.now_ms();
        let wait_ms = match st.host.next_deadline() {
            Some(t) => ((t - now).max(0.0)).min(40.0),
            None => 40.0,
        };
        let first = rx.recv_timeout(Duration::from_secs_f64(wait_ms / 1000.0));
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
                                st.publish();
                                return;
                            }
                            n += 1;
                            if n >= 64 {
                                break;
                            }
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            st.publish();
                            return;
                        }
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        st.host.tick();
        if st.recording && st.clock.now_ms() - st.record_start >= RECORD_MAX_MS as f64 {
            st.finish_recording();
        }
    }
    st.publish();
}

/// Push the crosshair overlay state from a state snapshot. Helper for the UI.
pub fn push_overlay_from_state(rt: &Runtime, state: &PersistedState) {
    rt.set_overlay(state.crosshair.enabled, &active_crosshair_config(&state.crosshair));
}

/// Normalize a plan GUID string from a state record before restoring it.
pub fn pending_plan_is_valid(record: &OptimizerPendingRestore) -> bool {
    record.power_plan_changed && normalize_plan_guid(&record.original_power_plan).len() == 32
}
