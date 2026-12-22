//! Key-name <-> Windows virtual-key table. Names are the ones shown in the UI
//! and saved in settings.

pub const KEY_NAMES: &[&str] = &[
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "F1", "F2",
    "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Space", "Enter", "Tab", "Escape",
    "Backspace", "CapsLock", "Shift", "Ctrl", "Alt", "Up", "Down", "Left", "Right", "Insert",
    "Delete", "Home", "End", "PageUp", "PageDown", "Minus", "Equal", "Comma", "Period", "Slash",
    "Semicolon", "Quote", "BracketLeft", "BracketRight", "Backslash", "Backquote",
    "Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9", "Multiply",
    "Add", "Subtract", "Decimal", "Divide", "Pause", "PrintScreen", "NumLock", "ScrollLock",
];

/// Keys that can be chosen for macro actions (no F10: that is the stop key).
pub const MACRO_KEY_CHOICES: &[&str] = &[
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "Space",
    "Enter", "Tab", "Escape", "Shift", "Ctrl", "Alt", "Up", "Down", "Left", "Right", "F1", "F2",
    "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F11", "F12", "Pause", "PrintScreen",
];

pub const STOP_KEY: &str = "F10";
pub const VK_F10: u32 = 0x79;

/// Keys the user can choose to turn macros on and off. F10 is always the stop
/// key and is not in this list.
pub const TOGGLE_KEY_CHOICES: &[&str] = &[
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F11", "F12",
];

/// True when `name` can be used as the macro on/off toggle key.
pub fn toggle_key_valid(name: &str) -> bool {
    TOGGLE_KEY_CHOICES.iter().any(|k| *k == name)
}

pub const MOUSE_TRIGGER_NAMES: &[&str] = &[
    "LeftClick",
    "RightClick",
    "MiddleClick",
    "Mouse4",
    "Mouse5",
    "WheelUp",
    "WheelDown",
];

/// Key name -> Windows virtual-key code.
pub fn key_name_to_vk(name: &str) -> Option<u32> {
    let vk = match name {
        "Backspace" => 0x08,
        "Tab" => 0x09,
        "Enter" => 0x0d,
        "Shift" => 0xa0,
        "Ctrl" => 0xa2,
        "Alt" => 0xa4,
        "CapsLock" => 0x14,
        "Escape" => 0x1b,
        "Space" => 0x20,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "Left" => 0x25,
        "Up" => 0x26,
        "Right" => 0x27,
        "Down" => 0x28,
        "Insert" => 0x2d,
        "Delete" => 0x2e,
        "Minus" => 0xbd,
        "Equal" => 0xbb,
        "Comma" => 0xbc,
        "Period" => 0xbe,
        "Slash" => 0xbf,
        "Semicolon" => 0xba,
        "Quote" => 0xde,
        "BracketLeft" => 0xdb,
        "BracketRight" => 0xdd,
        "Backslash" => 0xdc,
        "Backquote" => 0xc0,
        "Num0" => 0x60,
        "Num1" => 0x61,
        "Num2" => 0x62,
        "Num3" => 0x63,
        "Num4" => 0x64,
        "Num5" => 0x65,
        "Num6" => 0x66,
        "Num7" => 0x67,
        "Num8" => 0x68,
        "Num9" => 0x69,
        "Multiply" => 0x6a,
        "Add" => 0x6b,
        "Subtract" => 0x6d,
        "Decimal" => 0x6e,
        "Divide" => 0x6f,
        "Pause" => 0x13,
        "PrintScreen" => 0x2c,
        "NumLock" => 0x90,
        "ScrollLock" => 0x91,
        _ => {
            let bytes = name.as_bytes();
            if bytes.len() == 1 {
                // Single letters are accepted in lower case too ("f" -> "F").
                let c = bytes[0].to_ascii_uppercase();
                if c.is_ascii_uppercase() || c.is_ascii_digit() {
                    c as u32
                } else {
                    return None;
                }
            } else if let Some(num) = name.strip_prefix('F') {
                match num.parse::<u32>() {
                    Ok(n) if (1..=12).contains(&n) => 0x6f + n,
                    _ => return None,
                }
            } else {
                return None;
            }
        }
    };
    Some(vk)
}

/// Windows virtual-key code -> key name (generic names for Shift/Ctrl/Alt).
pub fn vk_to_key_name(vk: u32) -> Option<&'static str> {
    let name = match vk {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0d => "Enter",
        0x10 | 0xa0 | 0xa1 => "Shift",
        0x11 | 0xa2 | 0xa3 => "Ctrl",
        0x12 | 0xa4 | 0xa5 => "Alt",
        0x14 => "CapsLock",
        0x1b => "Escape",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2d => "Insert",
        0x2e => "Delete",
        0xbd => "Minus",
        0xbb => "Equal",
        0xbc => "Comma",
        0xbe => "Period",
        0xbf => "Slash",
        0xba => "Semicolon",
        0xde => "Quote",
        0xdb => "BracketLeft",
        0xdd => "BracketRight",
        0xdc => "Backslash",
        0xc0 => "Backquote",
        0x13 => "Pause",
        0x2c => "PrintScreen",
        0x90 => "NumLock",
        0x91 => "ScrollLock",
        0x60..=0x69 => {
            return Some(
                [
                    "Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9",
                ][(vk - 0x60) as usize],
            );
        }
        0x6a => "Multiply",
        0x6b => "Add",
        0x6d => "Subtract",
        0x6e => "Decimal",
        0x6f => "Divide",
        0x30..=0x39 => {
            return Some(
                [
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
                ][(vk - 0x30) as usize],
            );
        }
        0x41..=0x5a => {
            return Some(
                [
                    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O",
                    "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
                ][(vk - 0x41) as usize],
            );
        }
        0x70..=0x7b => {
            return Some(
                [
                    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
                ][(vk - 0x70) as usize],
            );
        }
        _ => return None,
    };
    Some(name)
}

/// Trigger key names use the generic name: ShiftLeft / RShift / 0xA0 ... -> "Shift".
pub fn normalize_key_name(name: &str) -> &str {
    match name {
        "LShift" | "RShift" | "ShiftLeft" | "ShiftRight" | "Shift" => "Shift",
        "LCtrl" | "RCtrl" | "ControlLeft" | "ControlRight" | "Ctrl" => "Ctrl",
        "LAlt" | "RAlt" | "AltLeft" | "AltRight" | "Alt" => "Alt",
        other => other,
    }
}

pub fn is_mouse_trigger_name(name: &str) -> bool {
    MOUSE_TRIGGER_NAMES.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vk_round_trip() {
        for name in KEY_NAMES {
            let vk = key_name_to_vk(name).unwrap_or_else(|| panic!("no vk for {name}"));
            let back = vk_to_key_name(vk).unwrap_or_else(|| panic!("no name for vk {vk:#x}"));
            assert_eq!(normalize_key_name(back), normalize_key_name(name));
        }
    }

    #[test]
    fn toggle_key_choices_are_real_keys_and_never_f10() {
        for key in TOGGLE_KEY_CHOICES {
            assert!(key_name_to_vk(key).is_some(), "{key} has no vk");
            assert!(toggle_key_valid(key));
        }
        assert!(!toggle_key_valid("F10"));
        assert!(!toggle_key_valid(""));
        assert!(!toggle_key_valid("NotAKey"));
        for key in TOGGLE_KEY_CHOICES {
            let vk = key_name_to_vk(key).unwrap();
            assert_ne!(vk, VK_F10);
        }
    }

    #[test]
    fn f10_is_stop_key() {
        assert_eq!(key_name_to_vk(STOP_KEY), Some(VK_F10));
        assert_eq!(vk_to_key_name(VK_F10), Some("F10"));
    }

    #[test]
    fn lowercase_letter_names_map_to_the_same_vk() {
        assert_eq!(key_name_to_vk("f"), Some(0x46));
        assert_eq!(key_name_to_vk("f"), key_name_to_vk("F"));
        assert_eq!(key_name_to_vk("5"), Some(0x35));
        assert_eq!(key_name_to_vk("-"), None);
        assert_eq!(key_name_to_vk("foo"), None);
    }

    #[test]
    fn shift_variants_normalize() {
        assert_eq!(normalize_key_name("ShiftLeft"), "Shift");
        assert_eq!(normalize_key_name("RShift"), "Shift");
        assert_eq!(normalize_key_name("S"), "S");
    }
}
