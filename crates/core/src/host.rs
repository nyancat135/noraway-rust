//! Macro host: connects triggers (keys, mouse buttons, controller buttons) to
//! macro sequences. It does not know how actions are sent: an `ActionSink`
//! does that (SendInput on Windows, a recorder in tests).

use std::collections::BTreeMap;

use crate::engine::{
    Clock, EmittedAction, MachineAction, PlannedStep, TriggerMachine, action_id, plan_sequence,
};
use crate::format::describe_emitted;
use crate::keymap::normalize_key_name;
use crate::types::{
    ControllerBinding, ControllerBindingMode, MacroAction, PadButton, PlaybackMode, Preset,
    Sequence, TriggerKind,
};

/// Where emitted actions go.
pub trait ActionSink {
    fn send(&mut self, action: &EmittedAction);
}

/// Collects actions in memory. Handy for tests and dry runs.
#[derive(Default)]
pub struct RecordingSink {
    pub sent: Vec<EmittedAction>,
}

impl ActionSink for RecordingSink {
    fn send(&mut self, action: &EmittedAction) {
        self.sent.push(action.clone());
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct HostConfig {
    pub macros_enabled: bool,
    pub presets: Vec<Preset>,
    pub sequences: Vec<Sequence>,
    pub controller_bindings: Vec<ControllerBinding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputKind {
    Out,
    Info,
    Warn,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutputEntry {
    pub seq: u64,
    pub t: f64,
    pub text: String,
    pub kind: OutputKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunningInfo {
    pub key: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct HostStatus {
    pub enabled: bool,
    pub running: Vec<RunningInfo>,
    pub output: Vec<OutputEntry>,
    pub message: String,
    pub runs: u64,
    pub actions: u64,
}

const MAX_OUTPUT: usize = 80;

// ---------- one running sequence ----------

struct SequenceRunner {
    actions: Vec<MacroAction>,
    steps: Vec<PlannedStep>,
    idx: usize,
    run_start: f64,
    hold_floor_ms: u32,
    repeat: bool,
    repeat_gap_ms: u32,
    next_run_at: Option<f64>,
    held: Vec<(String, EmittedAction)>,
    label: String,
}

impl SequenceRunner {
    fn new(
        actions: Vec<MacroAction>,
        hold_floor_ms: u32,
        repeat: bool,
        repeat_gap_ms: u32,
        now: f64,
        label: String,
    ) -> Self {
        let steps = plan_sequence(&actions, hold_floor_ms);
        Self {
            actions,
            steps,
            idx: 0,
            run_start: now,
            hold_floor_ms,
            repeat,
            repeat_gap_ms,
            next_run_at: None,
            held: Vec::new(),
            label,
        }
    }

    fn begin_run(&mut self, now: f64) {
        self.steps = plan_sequence(&self.actions, self.hold_floor_ms);
        self.idx = 0;
        self.run_start = now;
        self.next_run_at = None;
    }

    fn fire(&mut self, step: &PlannedStep, emit: &mut dyn FnMut(&EmittedAction)) {
        let a = &step.action;
        let id = action_id(a);
        if !id.is_empty() {
            if a.is_down() && !matches!(a, EmittedAction::Move { .. }) {
                self.held.retain(|(k, _)| k != &id);
                self.held.push((id, a.clone()));
            } else {
                self.held.retain(|(k, _)| k != &id);
            }
        }
        emit(a);
    }

    /// Send every step that is due at `now`. Returns true when a single run has finished.
    fn poll(&mut self, now: f64, emit: &mut dyn FnMut(&EmittedAction)) -> bool {
        loop {
            if let Some(t) = self.next_run_at {
                if now + 0.5 < t {
                    return false;
                }
                self.begin_run(t);
            }
            while self.idx < self.steps.len()
                && self.run_start + self.steps[self.idx].at <= now + 0.5
            {
                let step = self.steps[self.idx].clone();
                self.fire(&step, emit);
                self.idx += 1;
            }
            if self.idx >= self.steps.len() {
                if self.repeat && !self.steps.is_empty() {
                    let last = self.steps.last().map(|s| s.at).unwrap_or(0.0);
                    self.next_run_at = Some(self.run_start + last + self.repeat_gap_ms as f64);
                    continue;
                }
                return true;
            }
            return false;
        }
    }

    fn next_deadline(&self) -> Option<f64> {
        if let Some(t) = self.next_run_at {
            return Some(t);
        }
        self.steps.get(self.idx).map(|s| self.run_start + s.at)
    }

    fn stop(&mut self, emit: &mut dyn FnMut(&EmittedAction)) {
        self.next_run_at = None;
        let mut items = std::mem::take(&mut self.held);
        items.reverse();
        for (_, a) in items {
            match a {
                EmittedAction::Key { key, .. } => emit(&EmittedAction::Key { key, down: false }),
                EmittedAction::Mouse { button, .. } => {
                    emit(&EmittedAction::Mouse { button, down: false })
                }
                EmittedAction::Pad { button, key, .. } => {
                    emit(&EmittedAction::Pad { button, key, down: false })
                }
                EmittedAction::Move { .. } => {}
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum MachineTrigger {
    Preset { kind: TriggerKind, code: String },
    Pad,
}

struct MachineEntry {
    sig: String,
    trigger: MachineTrigger,
    machine: TriggerMachine,
}

/// MacroHost connects triggers to macro sequences.
pub struct MacroHost<S: ActionSink, C: Clock> {
    sink: S,
    clock: C,
    cfg: HostConfig,
    machines: BTreeMap<String, MachineEntry>,
    runners: BTreeMap<String, SequenceRunner>,
    output: Vec<OutputEntry>,
    out_seq: u64,
    message: String,
    run_count: u64,
    action_count: u64,
    capture: bool,
}

impl<S: ActionSink, C: Clock> MacroHost<S, C> {
    pub fn new(sink: S, clock: C) -> Self {
        Self {
            sink,
            clock,
            cfg: HostConfig::default(),
            machines: BTreeMap::new(),
            runners: BTreeMap::new(),
            output: Vec::new(),
            out_seq: 0,
            message: String::new(),
            run_count: 0,
            action_count: 0,
            capture: false,
        }
    }

    pub fn sink(&self) -> &S {
        &self.sink
    }

    pub fn sink_mut(&mut self) -> &mut S {
        &mut self.sink
    }

    /// While true, triggers are ignored (the user is choosing a new trigger key). F10 still works.
    pub fn set_capture(&mut self, on: bool) {
        self.capture = on;
    }

    pub fn config(&self) -> &HostConfig {
        &self.cfg
    }

    pub fn status(&self) -> HostStatus {
        HostStatus {
            enabled: self.cfg.macros_enabled,
            running: self
                .runners
                .iter()
                .map(|(key, r)| RunningInfo {
                    key: key.clone(),
                    label: r.label.clone(),
                })
                .collect(),
            output: self.output.clone(),
            message: self.message.clone(),
            runs: self.run_count,
            actions: self.action_count,
        }
    }

    pub fn is_running(&self, key: &str) -> bool {
        self.runners.contains_key(key)
    }

    fn sequence_for(&self, sequence_id: &str) -> Option<&Sequence> {
        self.cfg.sequences.iter().find(|s| s.id == sequence_id)
    }

    /// Apply new presets, sequences and bindings from the UI.
    pub fn sync(&mut self, cfg: HostConfig) {
        let was_enabled = self.cfg.macros_enabled;
        self.cfg = cfg;
        let mut next: BTreeMap<String, MachineEntry> = BTreeMap::new();

        let presets = self.cfg.presets.clone();
        let bindings = self.cfg.controller_bindings.clone();
        let mut to_stop: Vec<String> = Vec::new();

        for p in &presets {
            if !p.enabled {
                continue;
            }
            let seq = self.sequence_for(&p.sequence_id);
            let sig = serde_json::to_string(&(
                &p.trigger,
                p.playback,
                p.confirm_on_release,
                p.repeat_gap_ms,
                p.button_hold_ms,
                &p.sequence_id,
                seq.map(|s| &s.actions),
            ))
            .unwrap_or_default();
            let key = format!("preset:{}", p.id);
            if let Some(old) = self.machines.get(&key) {
                if old.sig == sig {
                    if let Some(old) = self.machines.remove(&key) {
                        next.insert(key, old);
                    }
                    continue;
                }
                to_stop.push(key.clone());
            }
            next.insert(
                key,
                MachineEntry {
                    sig,
                    trigger: MachineTrigger::Preset {
                        kind: p.trigger.kind,
                        code: p.trigger.code.clone(),
                    },
                    machine: TriggerMachine::new(p.playback, p.confirm_on_release),
                },
            );
        }

        for b in &bindings {
            let seq = self.sequence_for(&b.sequence_id);
            let sig = serde_json::to_string(&(
                b.playback,
                b.repeat_gap_ms,
                &b.name,
                &b.sequence_id,
                seq.map(|s| &s.actions),
            ))
            .unwrap_or_default();
            let key = format!("pad:{}", b.button.key());
            if let Some(old) = self.machines.get(&key) {
                if old.sig == sig {
                    if let Some(old) = self.machines.remove(&key) {
                        next.insert(key, old);
                    }
                    continue;
                }
                to_stop.push(key.clone());
            }
            let mode = if b.playback == ControllerBindingMode::Repeat {
                PlaybackMode::Toggle
            } else {
                PlaybackMode::Tap
            };
            next.insert(
                key,
                MachineEntry {
                    sig,
                    trigger: MachineTrigger::Pad,
                    machine: TriggerMachine::new(mode, false),
                },
            );
        }

        // Machines that no longer exist are stopped too.
        for key in self.machines.keys() {
            if !next.contains_key(key) {
                to_stop.push(key.clone());
            }
        }
        for key in to_stop {
            if let Some(entry) = self.machines.get_mut(&key) {
                entry.machine.reset();
            }
            self.stop_run(&key, true);
        }
        self.machines = next;

        if was_enabled && !self.cfg.macros_enabled {
            self.stop_all("Macros disabled.");
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if self.cfg.macros_enabled == enabled {
            return;
        }
        self.cfg.macros_enabled = enabled;
        if !enabled {
            self.stop_all("Macros disabled.");
            return;
        }
        self.message =
            "Macros enabled. Press a trigger to run a macro. F10 stops all macros.".to_string();
        self.add_output(OutputKind::Info, "Macros enabled".to_string());
    }

    /// Raw key trigger from the raw input thread (vk already mapped to a key name).
    pub fn handle_key(&mut self, raw_name: &str, down: bool) {
        if self.capture {
            return;
        }
        let name = normalize_key_name(raw_name).to_string();
        let keys: Vec<String> = self
            .machines
            .iter()
            .filter(|(_, e)| match &e.trigger {
                MachineTrigger::Preset {
                    kind: TriggerKind::Key,
                    code,
                } => normalize_key_name(code) == name,
                _ => false,
            })
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            self.drive_machine(&key, down);
        }
    }

    pub fn handle_mouse(&mut self, name: &str, down: bool) {
        if self.capture {
            return;
        }
        let keys: Vec<String> = self
            .machines
            .iter()
            .filter(|(_, e)| match &e.trigger {
                MachineTrigger::Preset {
                    kind: TriggerKind::Mouse,
                    code,
                } => code == name,
                _ => false,
            })
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            self.drive_machine(&key, down);
        }
    }

    pub fn handle_pad(&mut self, button: PadButton, down: bool) {
        if self.capture {
            return;
        }
        let key = format!("pad:{}", button.key());
        if self.machines.contains_key(&key) {
            self.drive_machine(&key, down);
        }
    }

    fn drive_machine(&mut self, key: &str, down: bool) {
        let action = match self.machines.get_mut(key) {
            Some(entry) => {
                if down {
                    entry.machine.press()
                } else {
                    entry.machine.release()
                }
            }
            None => return,
        };
        self.apply_machine_action(key, action);
    }

    fn apply_machine_action(&mut self, key: &str, action: MachineAction) {
        match action {
            MachineAction::None => {}
            MachineAction::Start { repeat } => self.start_machine_run(key, repeat),
            MachineAction::Stop => self.stop_run(key, true),
        }
    }

    fn start_machine_run(&mut self, key: &str, repeat: bool) {
        if let Some(id) = key.strip_prefix("preset:") {
            let Some(p) = self.cfg.presets.iter().find(|p| p.id == id).cloned() else {
                return;
            };
            let seq = self.sequence_for(&p.sequence_id).cloned();
            self.start_run(
                key,
                seq.as_ref(),
                RunOptions {
                    repeat,
                    repeat_gap_ms: p.repeat_gap_ms,
                    hold_floor_ms: p.button_hold_ms,
                    label: p.name.clone(),
                    bypass_enabled: false,
                },
            );
        } else if let Some(btn) = key.strip_prefix("pad:") {
            let Some(b) = self
                .cfg
                .controller_bindings
                .iter()
                .find(|b| b.button.key() == btn)
                .cloned()
            else {
                return;
            };
            let seq = self.sequence_for(&b.sequence_id).cloned();
            self.start_run(
                key,
                seq.as_ref(),
                RunOptions {
                    repeat,
                    repeat_gap_ms: b.repeat_gap_ms,
                    hold_floor_ms: 5,
                    label: b.name.clone(),
                    bypass_enabled: false,
                },
            );
        }
    }

    /// Play one preset a single time (the "Test preset" button). Works even when macros are disabled.
    pub fn test_preset(&mut self, preset_id: &str) {
        let Some(p) = self.cfg.presets.iter().find(|p| p.id == preset_id).cloned() else {
            return;
        };
        let seq = self.sequence_for(&p.sequence_id).cloned();
        let key = format!("test:{preset_id}");
        self.stop_run(&key, true);
        self.start_run(
            &key,
            seq.as_ref(),
            RunOptions {
                repeat: false,
                repeat_gap_ms: 0,
                hold_floor_ms: p.button_hold_ms,
                label: format!("Test · {}", p.name),
                bypass_enabled: true,
            },
        );
    }

    /// "Start selected macros": run every enabled preset that is included in playback, one time.
    pub fn start_selected(&mut self) -> usize {
        if !self.cfg.macros_enabled {
            self.set_message("Macros are disabled. Turn on Enable macros first.".to_string());
            return 0;
        }
        let selected: Vec<Preset> = self
            .cfg
            .presets
            .iter()
            .filter(|p| p.enabled && p.include_in_playback)
            .cloned()
            .collect();
        let mut started = 0usize;
        for p in &selected {
            let Some(seq) = self.sequence_for(&p.sequence_id).cloned() else {
                continue;
            };
            let key = format!("preset:{}", p.id);
            let had = self.runners.contains_key(&key);
            self.start_run(
                &key,
                Some(&seq),
                RunOptions {
                    repeat: false,
                    repeat_gap_ms: 0,
                    hold_floor_ms: p.button_hold_ms,
                    label: p.name.clone(),
                    bypass_enabled: false,
                },
            );
            if !had && self.runners.contains_key(&key) {
                started += 1;
            }
        }
        if started == 0 {
            let msg = if selected.is_empty() {
                "No presets are selected for playback. Turn on Include in playback for a preset."
            } else {
                "No selected preset has actions to send."
            };
            self.set_message(msg.to_string());
        } else {
            self.message = format!(
                "Started {started} selected preset{}.",
                if started == 1 { "" } else { "s" }
            );
        }
        started
    }

    /// Stop every running macro and release held keys. Used by F10 and Disable macros.
    pub fn stop_all(&mut self, reason: &str) {
        let keys: Vec<String> = self.machines.keys().cloned().collect();
        for key in keys {
            let stopped = self
                .machines
                .get_mut(&key)
                .map(|e| e.machine.reset())
                .unwrap_or(false);
            if stopped {
                self.stop_run(&key, false);
            }
        }
        let running: Vec<String> = self.runners.keys().cloned().collect();
        for key in running {
            self.stop_run(&key, false);
        }
        self.set_message(reason.to_string());
    }

    fn stop_run(&mut self, key: &str, _publish: bool) {
        let Some(mut runner) = self.runners.remove(key) else {
            return;
        };
        let emitted = self.emit_many(key, |emit| runner.stop(emit));
        let _ = emitted;
    }

    fn start_run(&mut self, key: &str, seq: Option<&Sequence>, o: RunOptions) {
        if !self.cfg.macros_enabled && !o.bypass_enabled {
            self.set_message("Macros are disabled. Turn on Enable macros first.".to_string());
            return;
        }
        if self.runners.contains_key(key) {
            return;
        }
        let Some(seq) = seq else {
            self.warn_empty(&o.label);
            return;
        };
        let steps = plan_sequence(&seq.actions, o.hold_floor_ms);
        if steps.is_empty() {
            self.warn_empty(&o.label);
            return;
        }
        let runner = SequenceRunner::new(
            seq.actions.clone(),
            o.hold_floor_ms,
            o.repeat,
            o.repeat_gap_ms,
            self.clock.now_ms(),
            o.label,
        );
        self.runners.insert(key.to_string(), runner);
        self.run_count += 1;
        self.tick();
    }

    fn warn_empty(&mut self, label: &str) {
        self.add_output(OutputKind::Warn, format!("{label}: no actions to send"));
        self.set_message(format!(
            "{label} has no actions. Add actions with Edit sequence."
        ));
    }

    fn set_message(&mut self, message: String) {
        self.message = message;
    }

    fn add_output(&mut self, kind: OutputKind, text: String) {
        self.out_seq += 1;
        let t = self.clock.now_ms();
        self.output.insert(
            0,
            OutputEntry {
                seq: self.out_seq,
                t,
                text,
                kind,
            },
        );
        self.output.truncate(MAX_OUTPUT);
    }

    /// Call this often (every few milliseconds). Sends actions whose time has come.
    pub fn tick(&mut self) {
        let now = self.clock.now_ms();
        let keys: Vec<String> = self.runners.keys().cloned().collect();
        let mut emitted: Vec<(String, EmittedAction)> = Vec::new();
        let mut finished: Vec<(String, String)> = Vec::new();
        for key in &keys {
            let Some(runner) = self.runners.get_mut(key) else {
                continue;
            };
            let k = key.clone();
            let done = runner.poll(now, &mut |a| emitted.push((k.clone(), a.clone())));
            if done {
                finished.push((key.clone(), runner.label.clone()));
            }
        }
        for (key, action) in emitted {
            self.emit(&key, &action);
        }
        for (key, label) in finished {
            self.runners.remove(&key);
            self.add_output(OutputKind::Info, format!("{label} finished"));
        }
    }

    fn emit_many(&mut self, key: &str, f: impl FnOnce(&mut dyn FnMut(&EmittedAction))) -> bool {
        let mut emitted: Vec<EmittedAction> = Vec::new();
        f(&mut |a| emitted.push(a.clone()));
        let any = !emitted.is_empty();
        for a in &emitted {
            self.emit(key, a);
        }
        any
    }

    fn emit(&mut self, _key: &str, action: &EmittedAction) {
        self.action_count += 1;
        self.sink.send(action);
        self.add_output(OutputKind::Out, describe_emitted(action));
    }

    /// Time in milliseconds of the next step that needs to run, if any.
    pub fn next_deadline(&self) -> Option<f64> {
        self.runners.values().filter_map(|r| r.next_deadline()).reduce(f64::min)
    }
}

struct RunOptions {
    repeat: bool,
    repeat_gap_ms: u32,
    hold_floor_ms: u32,
    label: String,
    bypass_enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::create_default_state;
    use crate::types::{PersistedState, PresetTrigger};
    use std::cell::Cell;

    struct FakeClock(Cell<f64>);
    impl FakeClock {
        fn new() -> Self {
            Self(Cell::new(0.0))
        }
        fn set(&self, ms: f64) {
            self.0.set(ms);
        }
    }
    impl Clock for &FakeClock {
        fn now_ms(&self) -> f64 {
            self.0.get()
        }
    }

    fn cfg_from_state(state: &PersistedState, enabled: bool) -> HostConfig {
        HostConfig {
            macros_enabled: enabled,
            presets: state.presets.clone(),
            sequences: state.sequences.clone(),
            controller_bindings: state.controller_bindings.clone(),
        }
    }

    fn default_cfg(enabled: bool) -> HostConfig {
        cfg_from_state(&create_default_state(), enabled)
    }

    fn key_events(sink: &RecordingSink) -> Vec<(String, bool)> {
        sink.sent
            .iter()
            .filter_map(|a| match a {
                EmittedAction::Key { key, down } => Some((key.clone(), *down)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn tap_trigger_runs_once_with_delays() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        host.sync(default_cfg(true));
        // Pick up: F down, 30 ms, F up.
        host.handle_key("F", true);
        assert!(host.is_running("preset:p-pick-up"));
        assert_eq!(key_events(host.sink()), vec![("F".to_string(), true)]);
        clock.set(10.0);
        host.tick();
        assert_eq!(key_events(host.sink()).len(), 1);
        clock.set(30.0);
        host.tick();
        assert_eq!(
            key_events(host.sink()),
            vec![("F".to_string(), true), ("F".to_string(), false)]
        );
        assert!(!host.is_running("preset:p-pick-up"));
        host.handle_key("F", false);
        assert_eq!(host.status().runs, 1);
        assert_eq!(host.status().actions, 2);
        assert!(host.status().output[0].text.contains("finished"));
    }

    #[test]
    fn confirm_on_release_runs_on_release() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        host.sync(default_cfg(true));
        // Double edit (trigger S) has confirmOnRelease: true.
        host.handle_key("S", true);
        host.tick();
        assert!(host.sink().sent.is_empty());
        host.handle_key("S", false);
        assert!(host.is_running("preset:p-double-edit"));
        clock.set(1000.0);
        host.tick();
        // 13 steps: 6 key/mouse down/up pairs and one mouse pair = 8 presses/releases... count emitted actions
        assert_eq!(host.sink().sent.len(), 8);
        assert!(!host.is_running("preset:p-double-edit"));
        // Every press has its release.
        let downs = host.sink().sent.iter().filter(|a| a.is_down()).count();
        let ups = host.sink().sent.iter().filter(|a| !a.is_down()).count();
        assert_eq!(downs, ups);
    }

    #[test]
    fn toggle_trigger_loops_until_pressed_again() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        let mut cfg = default_cfg(true);
        let toggle = cfg.presets.iter_mut().find(|p| p.id == "p-pick-up").unwrap();
        toggle.playback = PlaybackMode::Toggle;
        toggle.repeat_gap_ms = 20;
        host.sync(cfg);
        host.handle_key("F", true);
        host.handle_key("F", false);
        assert!(host.is_running("preset:p-pick-up"));
        clock.set(500.0);
        host.tick();
        // 30 ms sequence + 20 ms gap -> a run every 50 ms: emits at 0, 30, 50, 80, 100, ...
        let events = key_events(host.sink());
        assert!(events.len() >= 6, "events: {events:?}");
        assert!(host.is_running("preset:p-pick-up"));
        host.handle_key("F", true);
        assert!(!host.is_running("preset:p-pick-up"));
        let downs = host.sink().sent.iter().filter(|a| a.is_down()).count();
        let ups = host.sink().sent.iter().filter(|a| !a.is_down()).count();
        assert_eq!(downs, ups, "stop must release held keys");
    }

    #[test]
    fn hold_trigger_repeats_while_held() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        let mut cfg = default_cfg(true);
        let p = cfg.presets.iter_mut().find(|p| p.id == "p-elevator-90s").unwrap();
        p.repeat_gap_ms = 10;
        host.sync(cfg);
        host.handle_key("Y", true);
        assert!(host.is_running("preset:p-elevator-90s"));
        host.handle_key("Y", true); // auto repeat ignored
        clock.set(200.0);
        host.tick();
        let count_while_held = host.sink().sent.len();
        assert!(count_while_held > 0);
        // Stop while a key is held down: the stop releases it.
        clock.set(225.0); // in the middle of a run (W down at 200, W up at 260)
        host.tick();
        clock.set(230.0);
        host.handle_key("Y", false);
        assert!(!host.is_running("preset:p-elevator-90s"));
        let last = host.sink().sent.last().unwrap();
        assert!(!last.is_down(), "the last emitted action must release a key: {last:?}");
    }

    #[test]
    fn stop_all_releases_every_held_key() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        let mut cfg = default_cfg(true);
        let p = cfg.presets.iter_mut().find(|p| p.id == "p-drag-edit").unwrap();
        p.playback = PlaybackMode::Toggle;
        p.repeat_gap_ms = 500;
        host.sync(cfg);
        host.handle_key("T", true);
        clock.set(15.0); // G is down (0) and up (25) not yet sent
        host.tick();
        assert_eq!(key_events(host.sink()), vec![("G".to_string(), true)]);
        host.stop_all("Stopped (F10).");
        assert_eq!(host.status().message, "Stopped (F10).");
        assert!(!host.is_running("preset:p-drag-edit"));
        assert_eq!(key_events(host.sink()).last().unwrap(), &("G".to_string(), false));
    }

    #[test]
    fn disabled_macros_ignore_triggers_but_test_still_works() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        host.sync(default_cfg(false));
        host.handle_key("F", true);
        assert!(host.sink().sent.is_empty());
        assert_eq!(host.start_selected(), 0);
        assert_eq!(
            host.status().message,
            "Macros are disabled. Turn on Enable macros first."
        );
        host.test_preset("p-pick-up");
        assert_eq!(key_events(host.sink()), vec![("F".to_string(), true)]);
        clock.set(30.0);
        host.tick();
        assert_eq!(key_events(host.sink()).len(), 2);
        assert_eq!(host.status().runs, 1);
    }

    #[test]
    fn disabling_stops_running_macros() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        let mut cfg = default_cfg(true);
        let p = cfg.presets.iter_mut().find(|p| p.id == "p-pick-up").unwrap();
        p.playback = PlaybackMode::Toggle;
        host.sync(cfg.clone());
        host.handle_key("F", true);
        assert!(host.is_running("preset:p-pick-up"));
        host.set_enabled(false);
        assert!(!host.is_running("preset:p-pick-up"));
        assert_eq!(host.status().message, "Macros disabled.");
        assert_eq!(key_events(host.sink()), vec![("F".to_string(), true), ("F".to_string(), false)]);
        cfg.macros_enabled = false;
        host.sync(cfg);
        assert!(!host.status().enabled);
    }

    #[test]
    fn mouse_trigger_and_pad_binding() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        let mut state = create_default_state();
        // Give "Pick up" (F down, 30, F up) a mouse trigger and a pad binding.
        state.presets.iter_mut().find(|p| p.id == "p-pick-up").unwrap().trigger =
            PresetTrigger::mouse("Mouse4");
        let (mut binding, seq) = crate::presets::create_controller_binding(PadButton::Y, "Pad pick up");
        binding.repeat_gap_ms = 20;
        let mut seq = seq;
        seq.actions = state.sequences.iter().find(|s| s.id == "seq-pick-up").unwrap().actions.clone();
        state.sequences.push(seq);
        state.controller_bindings.push(binding);
        host.sync(cfg_from_state(&state, true));

        host.handle_mouse("Mouse4", true);
        assert!(host.is_running("preset:p-pick-up"));
        clock.set(30.0);
        host.tick();
        assert_eq!(key_events(host.sink()).len(), 2);

        // Pad button Y runs its binding once per press.
        host.handle_pad(PadButton::Y, true);
        host.handle_pad(PadButton::Y, false);
        assert!(host.is_running("pad:y"));
        clock.set(60.0);
        host.tick();
        assert_eq!(key_events(host.sink()).len(), 4);
        assert!(!host.is_running("pad:y"));

        // Repeat binding loops on press, stops on second press.
        let mut state2 = state.clone();
        state2.controller_bindings[0].playback = ControllerBindingMode::Repeat;
        host.sync(cfg_from_state(&state2, true));
        host.handle_pad(PadButton::Y, true);
        host.handle_pad(PadButton::Y, false);
        assert!(host.is_running("pad:y"));
        clock.set(200.0);
        host.tick();
        let before = key_events(host.sink()).len();
        assert!(before > 4);
        host.handle_pad(PadButton::Y, true);
        assert!(!host.is_running("pad:y"));
        let downs = host.sink().sent.iter().filter(|a| a.is_down()).count();
        let ups = host.sink().sent.iter().filter(|a| !a.is_down()).count();
        assert_eq!(downs, ups);
    }

    #[test]
    fn capture_ignores_triggers() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        host.sync(default_cfg(true));
        host.set_capture(true);
        host.handle_key("F", true);
        assert!(host.sink().sent.is_empty());
        host.set_capture(false);
        host.handle_key("F", true);
        assert!(!host.sink().sent.is_empty());
    }

    #[test]
    fn start_selected_runs_included_presets_once() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        host.sync(default_cfg(true));
        // Default: 6 presets enabled and included in playback.
        assert_eq!(host.start_selected(), 6);
        assert_eq!(host.status().running.len(), 6);
        assert_eq!(host.status().message, "Started 6 selected presets.");
        clock.set(10_000.0);
        host.tick();
        assert!(host.status().running.is_empty());
        let downs = host.sink().sent.iter().filter(|a| a.is_down()).count();
        let ups = host.sink().sent.iter().filter(|a| !a.is_down()).count();
        assert_eq!(downs, ups);
    }

    #[test]
    fn next_deadline_points_at_next_step() {
        let clock = FakeClock::new();
        let mut host = MacroHost::new(RecordingSink::default(), &clock);
        host.sync(default_cfg(true));
        assert!(host.next_deadline().is_none());
        host.handle_key("F", true);
        // start_run already sent the step at 0 ms; the next one is the key release at 30 ms.
        assert_eq!(host.next_deadline(), Some(30.0));
    }
}
