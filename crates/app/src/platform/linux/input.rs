//! Linux macro playback through the kernel `uinput` device (`/dev/uinput`).
//!
//! Noraway creates one virtual keyboard + mouse device with the kernel. Every
//! emitted macro action becomes real `input_event` records, so the focused
//! window (game or editor) receives normal keyboard and mouse input.
//!
//! Access: `/dev/uinput` is normally owned by root. Run Noraway as root, or
//! add a udev rule and add your user to the `input` group. When the device
//! cannot be opened, the app keeps working and the speed screen shows why.

use std::ffi::c_ulong;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::sync::Mutex;

use noraway_core::engine::EmittedAction;
use noraway_core::types::MacroMouseButton;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const SYN_REPORT: u16 = 0;

const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_WHEEL: u16 = 8;

const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_SIDE: u16 = 0x113;
const BTN_EXTRA: u16 = 0x114;

// ioctl numbers from <linux/uinput.h> (same on every Linux architecture).
const UI_DEV_CREATE: c_ulong = 0x5501;
const UI_SET_EVBIT: c_ulong = 0x4004_5564;
const UI_SET_KEYBIT: c_ulong = 0x4004_5565;
const UI_SET_RELBIT: c_ulong = 0x4004_5566;
const UI_DEV_SETUP: c_ulong = 0x405c_5503;

pub const VIRTUAL_DEVICE_NAME: &str = "Noraway Virtual Input";

unsafe extern "C" {
    fn ioctl(fd: i32, request: c_ulong, ...) -> i32;
}

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct InputEvent {
    tv_sec: i64,
    tv_usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

/// Linux evdev key code -> key name (the names used by the core key map).
/// The codes follow the AT keyboard tables in <linux/input-event-codes.h>.
pub fn evdev_to_key_name(code: u16) -> Option<&'static str> {
    let name = match code {
        1 => "Escape",
        2 => "1",
        3 => "2",
        4 => "3",
        5 => "4",
        6 => "5",
        7 => "6",
        8 => "7",
        9 => "8",
        10 => "9",
        11 => "0",
        12 => "Minus",
        13 => "Equal",
        14 => "Backspace",
        15 => "Tab",
        16 => "Q",
        17 => "W",
        18 => "E",
        19 => "R",
        20 => "T",
        21 => "Y",
        22 => "U",
        23 => "I",
        24 => "O",
        25 => "P",
        26 => "BracketLeft",
        27 => "BracketRight",
        28 => "Enter",
        29 => "Ctrl",
        30 => "A",
        31 => "S",
        32 => "D",
        33 => "F",
        34 => "G",
        35 => "H",
        36 => "J",
        37 => "K",
        38 => "L",
        39 => "Semicolon",
        40 => "Quote",
        41 => "Backquote",
        42 => "Shift",
        43 => "Backslash",
        44 => "Z",
        45 => "X",
        46 => "C",
        47 => "V",
        48 => "B",
        49 => "N",
        50 => "M",
        51 => "Comma",
        52 => "Period",
        53 => "Slash",
        56 => "Alt",
        57 => "Space",
        58 => "CapsLock",
        59 => "F1",
        60 => "F2",
        61 => "F3",
        62 => "F4",
        63 => "F5",
        64 => "F6",
        65 => "F7",
        66 => "F8",
        67 => "F9",
        68 => "F10",
        69 => "NumLock",
        70 => "ScrollLock",
        71 => "Num7",
        72 => "Num8",
        73 => "Num9",
        74 => "Subtract",
        75 => "Num4",
        76 => "Num5",
        77 => "Num6",
        78 => "Add",
        79 => "Num1",
        80 => "Num2",
        81 => "Num3",
        82 => "Num0",
        83 => "Decimal",
        87 => "F11",
        88 => "F12",
        98 => "Divide",
        99 => "PrintScreen",
        55 => "Multiply",
        119 => "Pause",
        102 => "Home",
        103 => "Up",
        104 => "PageUp",
        105 => "Left",
        106 => "Right",
        107 => "End",
        108 => "Down",
        109 => "PageDown",
        110 => "Insert",
        111 => "Delete",
        _ => return None,
    };
    Some(name)
}

/// Key names (the names used by the core key map) -> Linux evdev key code.
pub fn key_name_to_evdev(name: &str) -> Option<u16> {
    match name {
        "Backspace" => Some(14),
        "Tab" => Some(15),
        "Enter" => Some(28),
        "Shift" => Some(42),
        "Ctrl" => Some(29),
        "Alt" => Some(56),
        "CapsLock" => Some(58),
        "Escape" => Some(1),
        "Space" => Some(57),
        "PageUp" => Some(104),
        "PageDown" => Some(109),
        "End" => Some(107),
        "Home" => Some(102),
        "Left" => Some(105),
        "Up" => Some(103),
        "Right" => Some(106),
        "Down" => Some(108),
        "Insert" => Some(110),
        "Delete" => Some(111),
        "Minus" => Some(12),
        "Equal" => Some(13),
        "Comma" => Some(51),
        "Period" => Some(52),
        "Slash" => Some(53),
        "Semicolon" => Some(39),
        "Quote" => Some(40),
        "BracketLeft" => Some(26),
        "BracketRight" => Some(27),
        "Backslash" => Some(43),
        "Backquote" => Some(41),
        "A" => Some(30),
        "B" => Some(48),
        "C" => Some(46),
        "D" => Some(32),
        "E" => Some(18),
        "F" => Some(33),
        "G" => Some(34),
        "H" => Some(35),
        "I" => Some(23),
        "J" => Some(36),
        "K" => Some(37),
        "L" => Some(38),
        "M" => Some(50),
        "N" => Some(49),
        "O" => Some(24),
        "P" => Some(25),
        "Q" => Some(16),
        "R" => Some(19),
        "S" => Some(31),
        "T" => Some(20),
        "U" => Some(22),
        "V" => Some(47),
        "W" => Some(17),
        "X" => Some(45),
        "Y" => Some(21),
        "Z" => Some(44),
        "1" => Some(2),
        "2" => Some(3),
        "3" => Some(4),
        "4" => Some(5),
        "5" => Some(6),
        "6" => Some(7),
        "7" => Some(8),
        "8" => Some(9),
        "9" => Some(10),
        "0" => Some(11),
        "F1" => Some(59),
        "F2" => Some(60),
        "F3" => Some(61),
        "F4" => Some(62),
        "F5" => Some(63),
        "F6" => Some(64),
        "F7" => Some(65),
        "F8" => Some(66),
        "F9" => Some(67),
        "F10" => Some(68),
        "F11" => Some(87),
        "F12" => Some(88),
        "NumLock" => Some(69),
        "ScrollLock" => Some(70),
        "Num7" => Some(71),
        "Num8" => Some(72),
        "Num9" => Some(73),
        "Subtract" => Some(74),
        "Num4" => Some(75),
        "Num5" => Some(76),
        "Num6" => Some(77),
        "Add" => Some(78),
        "Num1" => Some(79),
        "Num2" => Some(80),
        "Num3" => Some(81),
        "Num0" => Some(82),
        "Decimal" => Some(83),
        "Divide" => Some(98),
        "PrintScreen" => Some(99),
        "Multiply" => Some(55),
        "Pause" => Some(119),
        _ => return None,
    }
}

/// All key codes the virtual device advertises.
const KEY_CODES: &[u16] = &[
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48,
    49, 50, 51, 52, 53, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88, 102, 103,
    104, 105, 106, 107, 108, 109, 110, 111,
    // numpad, lock, Pause and Print Screen
    55, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 98, 99, 119,
    // mouse buttons
    BTN_LEFT,
    BTN_RIGHT,
    BTN_MIDDLE,
    BTN_SIDE,
    BTN_EXTRA,
];

pub struct VirtualInput {
    file: File,
}

impl VirtualInput {
    fn open() -> Result<Self, String> {
        let file = OpenOptions::new()
            .write(true)
            .open("/dev/uinput")
            .map_err(|e| e.to_string())?;
        let fd = file.as_raw_fd();
        let mut name = [0u8; 80];
        let label = VIRTUAL_DEVICE_NAME.as_bytes();
        name[..label.len()].copy_from_slice(label);
        let setup = UinputSetup {
            id: InputId {
                bustype: 0x03, // BUS_USB
                vendor: 0x4e52,
                product: 0x5741,
                version: 1,
            },
            name,
            ff_effects_max: 0,
        };
        unsafe {
            if ioctl(fd, UI_SET_EVBIT, EV_KEY as i32) < 0 {
                return Err("cannot enable key events on /dev/uinput".to_string());
            }
            if ioctl(fd, UI_SET_EVBIT, EV_REL as i32) < 0 {
                return Err("cannot enable relative events on /dev/uinput".to_string());
            }
            for code in KEY_CODES {
                if ioctl(fd, UI_SET_KEYBIT, *code as i32) < 0 {
                    return Err(format!("cannot enable key code {code} on /dev/uinput"));
                }
            }
            for code in [REL_X, REL_Y, REL_WHEEL] {
                if ioctl(fd, UI_SET_RELBIT, code as i32) < 0 {
                    return Err(format!("cannot enable rel code {code} on /dev/uinput"));
                }
            }
            if ioctl(fd, UI_DEV_SETUP, &setup as *const UinputSetup) < 0 {
                return Err("UI_DEV_SETUP failed on /dev/uinput".to_string());
            }
            if ioctl(fd, UI_DEV_CREATE) < 0 {
                return Err("UI_DEV_CREATE failed on /dev/uinput".to_string());
            }
        }
        // Give the kernel and libinput a moment to see the new device.
        std::thread::sleep(std::time::Duration::from_millis(120));
        Ok(Self { file })
    }

    fn send_raw(&mut self, type_: u16, code: u16, value: i32) -> std::io::Result<()> {
        let ev = InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_,
            code,
            value,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                &ev as *const InputEvent as *const u8,
                std::mem::size_of::<InputEvent>(),
            )
        };
        self.file.write_all(bytes)
    }

    fn sync(&mut self) {
        let _ = self.send_raw(EV_SYN, SYN_REPORT, 0);
    }

    fn key(&mut self, code: u16, down: bool) {
        let _ = self.send_raw(EV_KEY, code, if down { 1 } else { 0 });
        self.sync();
    }

    fn rel(&mut self, code: u16, value: i32) {
        let _ = self.send_raw(EV_REL, code, value);
        self.sync();
    }

    fn button(&mut self, button: MacroMouseButton, down: bool) {
        match button {
            MacroMouseButton::Left => self.key(BTN_LEFT, down),
            MacroMouseButton::Right => self.key(BTN_RIGHT, down),
            MacroMouseButton::Middle => self.key(BTN_MIDDLE, down),
            MacroMouseButton::X1 => self.key(BTN_SIDE, down),
            MacroMouseButton::X2 => self.key(BTN_EXTRA, down),
            MacroMouseButton::WheelUp => self.rel(REL_WHEEL, 1),
            MacroMouseButton::WheelDown => self.rel(REL_WHEEL, -1),
        }
    }
}

struct State {
    device: Option<VirtualInput>,
    error: Option<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn hint(error: &str) -> String {
    format!(
        "Macro output on Linux needs write access to /dev/uinput ({error}). Run Noraway as root, or add a udev rule (KERNEL==\"uinput\", MODE=\"0660\", GROUP=\"input\") and add your user to the input group, then log in again."
    )
}

fn with_device(f: impl FnOnce(&mut VirtualInput)) {
    let mut guard = match STATE.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    if guard.is_none() {
        let state = match VirtualInput::open() {
            Ok(device) => State {
                device: Some(device),
                error: None,
            },
            Err(e) => {
                eprintln!("[noraway] virtual input device: {e}");
                State {
                    device: None,
                    error: Some(hint(&e)),
                }
            }
        };
        *guard = Some(state);
    }
    if let Some(state) = guard.as_mut() {
        if let Some(device) = state.device.as_mut() {
            f(device);
        }
    }
}

/// Create the virtual device early so an access error shows up in the UI.
pub fn init() {
    with_device(|_| {});
}

/// A clear message when `/dev/uinput` cannot be used, for the speed screen.
pub fn access_hint() -> Option<String> {
    let guard = match STATE.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    guard.as_ref().and_then(|s| s.error.clone())
}

pub fn send_action(action: &EmittedAction) {
    with_device(|dev| match action {
        EmittedAction::Key { key, down } => {
            if let Some(code) = key_name_to_evdev(normalize(key)) {
                dev.key(code, *down);
            }
        }
        EmittedAction::Mouse { button, down } => dev.button(*button, *down),
        EmittedAction::Move { dx, dy } => {
            if *dx != 0 {
                dev.rel(REL_X, *dx);
            }
            if *dy != 0 {
                dev.rel(REL_Y, *dy);
            }
        }
        EmittedAction::Pad { key, down, .. } => {
            if let Some(code) = key_name_to_evdev(normalize(key)) {
                dev.key(code, *down);
            }
        }
    });
}

fn normalize(name: &str) -> &str {
    noraway_core::keymap::normalize_key_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_name_maps_to_evdev_and_back() {
        for name in noraway_core::keymap::KEY_NAMES {
            let code = key_name_to_evdev(name).unwrap_or_else(|| panic!("no evdev code for {name}"));
            let back = evdev_to_key_name(code).unwrap_or_else(|| panic!("no name for {code}"));
            assert_eq!(back, *name, "round trip for {name}");
        }
    }

    #[test]
    fn f10_is_the_stop_key() {
        assert_eq!(key_name_to_evdev("F10"), Some(68));
        assert_eq!(evdev_to_key_name(68), Some("F10"));
    }

    #[test]
    fn digits_and_letters_match_linux_codes() {
        assert_eq!(key_name_to_evdev("A"), Some(30));
        assert_eq!(key_name_to_evdev("Z"), Some(44));
        assert_eq!(key_name_to_evdev("G"), Some(34));
        assert_eq!(key_name_to_evdev("E"), Some(18));
        assert_eq!(key_name_to_evdev("T"), Some(20));
        assert_eq!(key_name_to_evdev("W"), Some(17));
        assert_eq!(key_name_to_evdev("1"), Some(2));
        assert_eq!(key_name_to_evdev("0"), Some(11));
        assert_eq!(key_name_to_evdev("Space"), Some(57));
        assert_eq!(evdev_to_key_name(20), Some("T"));
    }

    #[test]
    fn event_record_is_24_bytes() {
        assert_eq!(std::mem::size_of::<InputEvent>(), 24);
        assert_eq!(std::mem::size_of::<UinputSetup>(), 92);
    }
}
