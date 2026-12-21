//! Text helpers shared by the UI: labels, trigger descriptions, number formats.

use crate::engine::EmittedAction;
use crate::types::{MacroMouseButton, PadButton, PresetTrigger, RateStat, TriggerKind};

pub fn mouse_button_label(button: MacroMouseButton) -> &'static str {
    match button {
        MacroMouseButton::Left => "Left click",
        MacroMouseButton::Right => "Right click",
        MacroMouseButton::Middle => "Middle click",
        MacroMouseButton::X1 => "Mouse 4",
        MacroMouseButton::X2 => "Mouse 5",
        MacroMouseButton::WheelUp => "Wheel up",
        MacroMouseButton::WheelDown => "Wheel down",
    }
}

pub fn pad_label(button: PadButton) -> &'static str {
    match button {
        PadButton::A => "A",
        PadButton::B => "B",
        PadButton::X => "X",
        PadButton::Y => "Y",
        PadButton::Lb => "LB",
        PadButton::Rb => "RB",
        PadButton::Lt => "LT",
        PadButton::Rt => "RT",
        PadButton::Back => "Back",
        PadButton::Start => "Start",
        PadButton::Ls => "LS",
        PadButton::Rs => "RS",
        PadButton::Up => "D-pad up",
        PadButton::Down => "D-pad down",
        PadButton::Left => "D-pad left",
        PadButton::Right => "D-pad right",
    }
}

/// Default keyboard key sent in place of a pad button (SendInput cannot send pad buttons).
pub fn pad_default_key(button: PadButton) -> &'static str {
    match button {
        PadButton::A => "F",
        PadButton::B => "Escape",
        PadButton::X => "R",
        PadButton::Y => "G",
        PadButton::Lb => "Q",
        PadButton::Rb => "E",
        PadButton::Lt => "",
        PadButton::Rt => "",
        PadButton::Back => "M",
        PadButton::Start => "Tab",
        PadButton::Ls => "Shift",
        PadButton::Rs => "C",
        PadButton::Up => "Up",
        PadButton::Down => "Down",
        PadButton::Left => "Left",
        PadButton::Right => "Right",
    }
}

/// Mouse trigger name ("Mouse4", "WheelUp") -> action mouse name.
pub fn trigger_to_mouse(name: &str) -> Option<MacroMouseButton> {
    match name {
        "LeftClick" => Some(MacroMouseButton::Left),
        "RightClick" => Some(MacroMouseButton::Right),
        "MiddleClick" => Some(MacroMouseButton::Middle),
        "Mouse4" => Some(MacroMouseButton::X1),
        "Mouse5" => Some(MacroMouseButton::X2),
        "WheelUp" => Some(MacroMouseButton::WheelUp),
        "WheelDown" => Some(MacroMouseButton::WheelDown),
        _ => None,
    }
}

pub fn mouse_to_trigger(button: MacroMouseButton) -> &'static str {
    match button {
        MacroMouseButton::Left => "LeftClick",
        MacroMouseButton::Right => "RightClick",
        MacroMouseButton::Middle => "MiddleClick",
        MacroMouseButton::X1 => "Mouse4",
        MacroMouseButton::X2 => "Mouse5",
        MacroMouseButton::WheelUp => "WheelUp",
        MacroMouseButton::WheelDown => "WheelDown",
    }
}

pub fn describe_emitted(a: &EmittedAction) -> String {
    match a {
        EmittedAction::Key { key, down } => {
            format!("Key {key} {}", if *down { "down" } else { "up" })
        }
        EmittedAction::Mouse { button, down } => format!(
            "Mouse {} {}",
            mouse_button_label(*button),
            if *down { "down" } else { "up" }
        ),
        EmittedAction::Move { dx, dy } => format!("Move {dx}, {dy} px"),
        EmittedAction::Pad {
            button,
            key,
            down,
        } => format!(
            "Pad {} → key {key} {}",
            pad_label(*button),
            if *down { "down" } else { "up" }
        ),
    }
}

pub fn describe_trigger(t: &PresetTrigger) -> String {
    if t.code.is_empty() {
        return "Not set".to_string();
    }
    if t.kind == TriggerKind::Mouse {
        let label = match t.code.as_str() {
            "LeftClick" => "Left click",
            "RightClick" => "Right click",
            "MiddleClick" => "Middle click",
            "Mouse4" => "Mouse 4",
            "Mouse5" => "Mouse 5",
            "WheelUp" => "Wheel up",
            "WheelDown" => "Wheel down",
            _ => t.code.as_str(),
        };
        return label.to_string();
    }
    t.code.clone()
}

pub fn format_int<T: Into<f64>>(n: T) -> String {
    let v = n.into().round() as i64;
    let neg = v < 0;
    let digits = v.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

pub fn format_rate<T: Into<f64>>(n: T) -> String {
    format!("{} Hz", format_int(n))
}

pub fn format_gap(ms: Option<f64>) -> String {
    match ms {
        Some(v) if v.is_finite() => {
            if v < 10.0 {
                format!("{v:.2} ms")
            } else {
                format!("{v:.1} ms")
            }
        }
        _ => "—".to_string(),
    }
}

pub fn format_fixed(v: Option<f64>, digits: usize) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.digits$}"),
        _ => "—".to_string(),
    }
}

pub fn empty_stat() -> RateStat {
    RateStat::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_numbers() {
        assert_eq!(format_int(1234567.0), "1,234,567");
        assert_eq!(format_int(999.0), "999");
        assert_eq!(format_rate(1000.0), "1,000 Hz");
        assert_eq!(format_gap(Some(1.234)), "1.23 ms");
        assert_eq!(format_gap(Some(12.34)), "12.3 ms");
        assert_eq!(format_gap(None), "—");
    }

    #[test]
    fn describes_triggers() {
        assert_eq!(describe_trigger(&PresetTrigger::mouse("Mouse4")), "Mouse 4");
        assert_eq!(describe_trigger(&PresetTrigger::key("S")), "S");
        assert_eq!(describe_trigger(&PresetTrigger::key("")), "Not set");
    }
}
