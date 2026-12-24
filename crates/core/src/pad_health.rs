//! Controller health helpers: raw XInput stick and trigger values to readable
//! numbers, and the battery text. Pure functions, unit tested here.

/// XInput stick axis (-32768..32767) -> -1.0..1.0.
pub fn stick_axis(value: i16) -> f32 {
    (value as f32 / 32767.0).clamp(-1.0, 1.0)
}

/// XInput trigger (0..255) -> 0.0..1.0.
pub fn trigger_fraction(value: u8) -> f32 {
    value as f32 / 255.0
}

/// Stick value as a whole percentage, for the readout.
pub fn stick_percent(value: f32) -> i32 {
    (value.clamp(-1.0, 1.0) * 100.0).round() as i32
}

/// Trigger value as a whole percentage.
pub fn trigger_percent(value: f32) -> i32 {
    (value.clamp(0.0, 1.0) * 100.0).round() as i32
}

/// XInput battery type and level -> plain text.
/// Type: 0 disconnected, 1 wired, 2 alkaline, 3 NiMH, 4 lithium.
/// Level: 0 empty, 1 low, 2 medium, 3 full.
pub fn battery_label(battery_type: u8, level: u8) -> String {
    match battery_type {
        0 => "No battery".to_string(),
        1 => "Wired (no battery)".to_string(),
        2..=4 => match level {
            0 => "Empty".to_string(),
            1 => "Low".to_string(),
            2 => "Medium".to_string(),
            3 => "Full".to_string(),
            _ => "Battery level unknown".to_string(),
        },
        _ => "Battery not read".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticks_and_triggers_map_to_fractions() {
        assert_eq!(stick_axis(0), 0.0);
        assert_eq!(stick_axis(32767), 1.0);
        assert_eq!(stick_axis(-32768), -1.0);
        assert!((stick_axis(16384) - 0.5).abs() < 0.001);
        assert_eq!(trigger_fraction(0), 0.0);
        assert_eq!(trigger_fraction(255), 1.0);
        assert!((trigger_fraction(128) - 0.502).abs() < 0.001);
        assert!(trigger_fraction(77) > 0.3 && trigger_fraction(77) < 0.31);
        assert_eq!(stick_percent(0.123), 12);
        assert_eq!(stick_percent(-0.126), -13);
        assert_eq!(trigger_percent(0.504), 50);
    }

    #[test]
    fn battery_text_is_honest() {
        assert_eq!(battery_label(1, 0), "Wired (no battery)");
        assert_eq!(battery_label(0, 0), "No battery");
        assert_eq!(battery_label(2, 3), "Full");
        assert_eq!(battery_label(4, 2), "Medium");
        assert_eq!(battery_label(3, 1), "Low");
        assert_eq!(battery_label(2, 0), "Empty");
        assert_eq!(battery_label(4, 9), "Battery level unknown");
        assert_eq!(battery_label(7, 0), "Battery not read");
    }
}
