//! Macro timing: plan a sequence of actions into timed steps and run triggers
//! (tap / hold / toggle). No platform calls live here.

use crate::types::{MacroAction, MacroMouseButton, PadButton, PlaybackMode};

/// Time source in milliseconds. Tests use a fake clock to check exact timing.
pub trait Clock {
    fn now_ms(&self) -> f64;
}

/// Real clock based on a monotonic timer.
pub struct RealClock {
    start: std::time::Instant,
}

impl RealClock {
    pub fn new() -> Self {
        Self {
            start: std::time::Instant::now(),
        }
    }
}

impl Default for RealClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for RealClock {
    fn now_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }
}

/// An action that leaves the macro engine and goes to the input sink.
#[derive(Clone, Debug, PartialEq)]
pub enum EmittedAction {
    Key {
        key: String,
        down: bool,
    },
    Mouse {
        button: MacroMouseButton,
        down: bool,
    },
    Move {
        dx: i32,
        dy: i32,
    },
    Pad {
        button: PadButton,
        key: String,
        down: bool,
    },
}

impl EmittedAction {
    pub fn is_down(&self) -> bool {
        match self {
            EmittedAction::Key { down, .. }
            | EmittedAction::Mouse { down, .. }
            | EmittedAction::Pad { down, .. } => *down,
            EmittedAction::Move { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannedStep {
    /// milliseconds after the sequence started
    pub at: f64,
    pub action: EmittedAction,
}

pub fn is_wheel_button(button: MacroMouseButton) -> bool {
    matches!(
        button,
        MacroMouseButton::WheelUp | MacroMouseButton::WheelDown
    )
}

/// True when the action has a pressed and a released state (key, mouse button, pad).
pub fn is_hold_action(action: &EmittedAction) -> bool {
    match action {
        EmittedAction::Move { .. } => false,
        EmittedAction::Mouse { button, .. } if is_wheel_button(*button) => false,
        _ => true,
    }
}

/// Identity used to pair a press with its release. Empty for actions without a held state.
pub fn action_id(action: &EmittedAction) -> String {
    match action {
        EmittedAction::Key { key, .. } => format!("key:{key}"),
        EmittedAction::Mouse { button, .. } => {
            if is_wheel_button(*button) {
                String::new()
            } else {
                format!("mouse:{button:?}")
            }
        }
        EmittedAction::Pad { button, .. } => format!("pad:{button:?}"),
        EmittedAction::Move { .. } => String::new(),
    }
}

/// Turn a macro sequence into timed steps.
/// Delay actions add to the time of every step after them.
/// `hold_floor_ms` keeps each press down for at least that long before its release.
pub fn plan_sequence(actions: &[MacroAction], hold_floor_ms: u32) -> Vec<PlannedStep> {
    let mut steps: Vec<PlannedStep> = Vec::new();
    let floor = hold_floor_ms as f64;
    let mut press_at: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    let mut t: f64 = 0.0;
    for a in actions {
        match a {
            MacroAction::Delay { ms, .. } => {
                t += *ms as f64;
                continue;
            }
            MacroAction::Move { dx, dy, .. } => {
                steps.push(PlannedStep {
                    at: t,
                    action: EmittedAction::Move { dx: *dx, dy: *dy },
                });
                continue;
            }
            MacroAction::Pad { key, .. } if key.is_empty() => continue, // pad action without a keyboard fallback sends nothing
            // A wheel step is one event: the recorded "release" must not turn one notch into two.
            MacroAction::Mouse { button, down, .. } if is_wheel_button(*button) && !*down => continue,
            _ => {}
        }
        let emitted = match a {
            MacroAction::Key { key, down, .. } => EmittedAction::Key {
                key: key.clone(),
                down: *down,
            },
            MacroAction::Mouse { button, down, .. } => EmittedAction::Mouse {
                button: *button,
                down: *down,
            },
            MacroAction::Pad {
                button, key, down, ..
            } => EmittedAction::Pad {
                button: *button,
                key: key.clone(),
                down: *down,
            },
            _ => continue,
        };
        let mut at = t;
        let id = action_id(&emitted);
        let hold = is_hold_action(&emitted);
        if hold {
            if emitted.is_down() {
                press_at.insert(id, at);
            } else if let Some(p) = press_at.remove(&id) {
                at = at.max(p + floor);
            }
        }
        steps.push(PlannedStep { at, action: emitted });
    }
    steps
}

/// What a trigger wants the host to do after a press or release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineAction {
    None,
    /// Start a run. `repeat` = true loops until stopped.
    Start { repeat: bool },
    /// Stop the running macro of this trigger.
    Stop,
}

/// State machine for one trigger.
/// * tap    - one run per press (or per release with confirmOnRelease)
/// * hold   - loop while the trigger is held (with confirmOnRelease: one run on release)
/// * toggle - press to start looping, press again to stop
#[derive(Clone, Debug)]
pub struct TriggerMachine {
    mode: PlaybackMode,
    confirm_on_release: bool,
    pressed: bool,
    pending: bool,
    active: bool,
}

impl TriggerMachine {
    pub fn new(mode: PlaybackMode, confirm_on_release: bool) -> Self {
        Self {
            mode,
            confirm_on_release,
            pressed: false,
            pending: false,
            active: false,
        }
    }

    pub fn press(&mut self) -> MachineAction {
        if self.pressed {
            return MachineAction::None; // ignore auto-repeat
        }
        self.pressed = true;
        if self.mode == PlaybackMode::Toggle && self.active && !self.confirm_on_release {
            self.set_active(false);
            return MachineAction::Stop;
        }
        if self.mode == PlaybackMode::Hold && self.active && !self.confirm_on_release {
            return MachineAction::None;
        }
        if self.confirm_on_release {
            self.pending = true;
            return MachineAction::None;
        }
        self.fire()
    }

    pub fn release(&mut self) -> MachineAction {
        if !self.pressed {
            return MachineAction::None;
        }
        self.pressed = false;
        if self.pending {
            self.pending = false;
            return self.fire();
        }
        if self.mode == PlaybackMode::Hold && self.active && !self.confirm_on_release {
            self.set_active(false);
            return MachineAction::Stop;
        }
        MachineAction::None
    }

    /// Emergency stop or master switch off. Returns true when a running loop was stopped.
    pub fn reset(&mut self) -> bool {
        self.pressed = false;
        self.pending = false;
        if self.active {
            self.set_active(false);
            return true;
        }
        false
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    fn fire(&mut self) -> MachineAction {
        if self.mode == PlaybackMode::Tap
            || (self.mode == PlaybackMode::Hold && self.confirm_on_release)
        {
            // A single run. It is not tracked as active, so the matching release does nothing.
            return MachineAction::Start { repeat: false };
        }
        if self.mode == PlaybackMode::Toggle {
            let next = !self.active;
            self.set_active(next);
            return if next {
                MachineAction::Start { repeat: true }
            } else {
                MachineAction::Stop
            };
        }
        self.set_active(true);
        MachineAction::Start { repeat: true }
    }

    fn set_active(&mut self, value: bool) {
        self.active = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(id: &str, k: &str, down: bool) -> MacroAction {
        MacroAction::Key {
            id: id.to_string(),
            key: k.to_string(),
            down,
        }
    }

    fn delay(id: &str, ms: u32) -> MacroAction {
        MacroAction::Delay {
            id: id.to_string(),
            ms,
        }
    }

    #[test]
    fn plan_keeps_order_and_adds_delays() {
        let actions = vec![
            key("1", "G", true),
            delay("2", 25),
            key("3", "G", false),
            MacroAction::Mouse {
                id: "4".into(),
                button: MacroMouseButton::Left,
                down: true,
            },
            delay("5", 25),
            MacroAction::Mouse {
                id: "6".into(),
                button: MacroMouseButton::Left,
                down: false,
            },
        ];
        let steps = plan_sequence(&actions, 0);
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[0].at, 0.0);
        assert_eq!(steps[1].at, 25.0);
        assert_eq!(steps[2].at, 25.0);
        assert_eq!(steps[3].at, 50.0);
    }

    #[test]
    fn hold_floor_pushes_release_later() {
        let actions = vec![key("1", "G", true), delay("2", 2), key("3", "G", false)];
        let steps = plan_sequence(&actions, 10);
        assert_eq!(steps[1].at, 10.0);
    }

    #[test]
    fn pad_action_without_key_is_skipped() {
        let actions = vec![
            MacroAction::Pad {
                id: "1".into(),
                button: PadButton::A,
                key: String::new(),
                down: true,
            },
            key("2", "A", true),
        ];
        let steps = plan_sequence(&actions, 0);
        assert_eq!(steps.len(), 1);
    }

    #[test]
    fn toggle_machine_starts_and_stops() {
        let mut m = TriggerMachine::new(PlaybackMode::Toggle, false);
        assert_eq!(m.press(), MachineAction::Start { repeat: true });
        assert_eq!(m.release(), MachineAction::None);
        assert!(m.is_active());
        assert_eq!(m.press(), MachineAction::Stop);
        assert_eq!(m.release(), MachineAction::None);
        assert!(!m.is_active());
    }

    #[test]
    fn hold_machine_repeats_while_held() {
        let mut m = TriggerMachine::new(PlaybackMode::Hold, false);
        assert_eq!(m.press(), MachineAction::Start { repeat: true });
        assert_eq!(m.press(), MachineAction::None); // auto repeat ignored
        assert_eq!(m.release(), MachineAction::Stop);
    }

    #[test]
    fn tap_with_confirm_on_release_fires_on_release() {
        let mut m = TriggerMachine::new(PlaybackMode::Tap, true);
        assert_eq!(m.press(), MachineAction::None);
        assert_eq!(m.release(), MachineAction::Start { repeat: false });
        assert!(!m.is_active());
    }

    #[test]
    fn hold_with_confirm_on_release_runs_once_on_release() {
        let mut m = TriggerMachine::new(PlaybackMode::Hold, true);
        assert_eq!(m.press(), MachineAction::None);
        assert_eq!(m.release(), MachineAction::Start { repeat: false });
    }
}
