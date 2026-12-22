//! Turns recorded key and mouse presses into editable sequence actions.
//!
//! The recorder records simple steps only (down and up, with the real gaps
//! between them). No smart timing and no random "human-like" delays.

use crate::types::{MacroAction, MacroMouseButton};

/// Longest recording (milliseconds) before the recorder stops by itself.
pub const RECORD_MAX_MS: u32 = 6000;
/// Most steps one recording may hold.
pub const RECORD_MAX_STEPS: usize = 80;

#[derive(Clone, Debug, PartialEq)]
pub enum RecordedInput {
    Key { key: String, down: bool },
    Mouse { button: MacroMouseButton, down: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecordedStep {
    /// Time since the recording started, in milliseconds.
    pub at_ms: u32,
    pub input: RecordedInput,
}

fn next_id(counter: &mut u32) -> String {
    *counter += 1;
    format!("rec-{}", counter)
}

/// Build the action list: a delay between steps (at least 5 ms), then the
/// key or mouse action. Keys and mouse buttons that are still held at the end
/// get a release step so playback can never leave a key stuck down.
pub fn build_recorded_actions(steps: &[RecordedStep]) -> Vec<MacroAction> {
    let mut out: Vec<MacroAction> = Vec::new();
    let mut counter = 0u32;
    let mut prev_ms = 0u32;
    let mut held: Vec<RecordedInput> = Vec::new();

    for step in steps.iter().take(RECORD_MAX_STEPS) {
        let at = step.at_ms.min(RECORD_MAX_MS);
        let gap = at.saturating_sub(prev_ms);
        if gap >= 5 {
            out.push(MacroAction::Delay { id: next_id(&mut counter), ms: gap.min(1000) });
        }
        prev_ms = at;
        match &step.input {
            RecordedInput::Key { key, down } => {
                if *down {
                    if !held.iter().any(|h| matches!(h, RecordedInput::Key { key: k, .. } if k == key)) {
                        held.push(step.input.clone());
                    }
                } else {
                    held.retain(|h| !matches!(h, RecordedInput::Key { key: k, .. } if k == key));
                }
                out.push(MacroAction::Key { id: next_id(&mut counter), key: key.clone(), down: *down });
            }
            RecordedInput::Mouse { button, down } => {
                if *down {
                    if !held.iter().any(|h| matches!(h, RecordedInput::Mouse { button: b, .. } if b == button)) {
                        held.push(step.input.clone());
                    }
                } else {
                    held.retain(|h| !matches!(h, RecordedInput::Mouse { button: b, .. } if b == button));
                }
                out.push(MacroAction::Mouse { id: next_id(&mut counter), button: *button, down: *down });
            }
        }
    }

    for leftover in held {
        match leftover {
            RecordedInput::Key { key, .. } => {
                out.push(MacroAction::Key { id: next_id(&mut counter), key, down: false });
            }
            RecordedInput::Mouse { button, .. } => {
                out.push(MacroAction::Mouse { id: next_id(&mut counter), button, down: false });
            }
        }
    }
    out
}

/// Short summary for the UI: steps with a real action (no delays) and the time span.
pub fn recording_summary(steps: &[RecordedStep]) -> String {
    let actions = steps.len();
    let last = steps.iter().map(|s| s.at_ms).max().unwrap_or(0);
    format!("{actions} steps in {:.1} s", last as f32 / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(at: u32, name: &str, down: bool) -> RecordedStep {
        RecordedStep { at_ms: at, input: RecordedInput::Key { key: name.to_string(), down } }
    }

    #[test]
    fn keys_become_actions_with_delays() {
        let steps = vec![key(0, "W", true), key(120, "W", false), key(400, "Space", true), key(450, "Space", false)];
        let actions = build_recorded_actions(&steps);
        let kinds: Vec<&str> = actions
            .iter()
            .map(|a| match a {
                MacroAction::Key { .. } => "key",
                MacroAction::Mouse { .. } => "mouse",
                MacroAction::Move { .. } => "move",
                MacroAction::Pad { .. } => "pad",
                MacroAction::Delay { .. } => "delay",
            })
            .collect();
        assert_eq!(kinds, vec!["key", "delay", "key", "delay", "key", "delay", "key"]);
        match &actions[1] {
            MacroAction::Delay { ms, .. } => assert_eq!(*ms, 120),
            _ => panic!("expected delay"),
        }
        // Unique action ids inside the sequence.
        let mut ids: Vec<&str> = actions.iter().map(|a| a.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), actions.len());
    }

    #[test]
    fn held_keys_and_buttons_are_released_at_the_end() {
        let steps = vec![
            key(0, "A", true),
            RecordedStep { at_ms: 50, input: RecordedInput::Mouse { button: MacroMouseButton::Left, down: true } },
        ];
        let actions = build_recorded_actions(&steps);
        let tail = &actions[actions.len() - 2..];
        assert!(matches!(tail[0], MacroAction::Key { ref key, down: false, .. } if key == "A"));
        assert!(matches!(tail[1], MacroAction::Mouse { button: MacroMouseButton::Left, down: false, .. }));
    }

    #[test]
    fn long_recordings_are_capped() {
        let mut steps = Vec::new();
        for i in 0..200u32 {
            steps.push(key(i * 20, "A", i % 2 == 0));
        }
        let actions = build_recorded_actions(&steps);
        let real = actions.iter().filter(|a| !a.is_delay()).count();
        assert!(real <= RECORD_MAX_STEPS + 2);
    }

    #[test]
    fn summary_names_steps_and_time() {
        let steps = vec![key(0, "W", true), key(1500, "W", false)];
        assert_eq!(recording_summary(&steps), "2 steps in 1.5 s");
    }
}
