//! Keyboard and mouse playback through `SendInput`.
//!
//! Injected events carry the extra info tag `NRWA` so the Raw Input monitor
//! can tell its own synthetic input from real hardware and skip it.

use std::mem::size_of;
use std::sync::atomic::{AtomicI32, Ordering};

use noraway_core::engine::EmittedAction;
use noraway_core::keymap::key_name_to_vk;
use noraway_core::types::MacroMouseButton;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSEINPUT, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL,
    MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSE_EVENT_FLAGS, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
};

/// Side buttons of the mouse (the `XBUTTON1` / `XBUTTON2` values of `mouseData`).
const XBUTTON1: u32 = 1;
const XBUTTON2: u32 = 2;

pub const EXTRA_INFO: usize = 0x4E52_5741; // "NRWA"

pub static INJECTED_KEYS: AtomicI32 = AtomicI32::new(0);
pub static INJECTED_MOUSE: AtomicI32 = AtomicI32::new(0);

/// Keys that need the extended flag when injected.
fn is_extended(vk: u16) -> bool {
    matches!(
        vk,
        0x21..=0x28 // PageUp, PageDown, End, Home, arrows
            | 0x2D | 0x2E // Insert, Delete
            | 0x90 | 0x2C | 0x91 // NumLock, PrintScreen, ScrollLock
            | 0xA3 | 0xA5 // Right Ctrl, Right Alt
            | 0x6F // Numpad divide
    )
}

unsafe fn send(mouse: bool, input: INPUT) -> bool {
    let counter = if mouse { &INJECTED_MOUSE } else { &INJECTED_KEYS };
    counter.fetch_add(1, Ordering::SeqCst);
    let sent = unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    if sent == 0 {
        counter.fetch_sub(1, Ordering::SeqCst);
        return false;
    }
    true
}

pub fn send_key(vk: u16, down: bool) -> bool {
    unsafe {
        let scan = MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16;
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        if scan != 0 && is_extended(vk) {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        let mut input = INPUT::default();
        input.r#type = INPUT_KEYBOARD;
        input.Anonymous = INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: EXTRA_INFO,
            },
        };
        send(false, input)
    }
}

pub fn send_key_name(name: &str, down: bool) -> bool {
    match key_name_to_vk(name) {
        Some(vk) => send_key(vk as u16, down),
        None => false,
    }
}

fn send_mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: u32) -> bool {
    let mut input = INPUT::default();
    input.r#type = INPUT_MOUSE;
    input.Anonymous = INPUT_0 {
        mi: MOUSEINPUT {
            dx,
            dy,
            mouseData: data,
            dwFlags: flags,
            time: 0,
            dwExtraInfo: EXTRA_INFO,
        },
    };
    unsafe { send(true, input) }
}

pub fn send_mouse_button(button: MacroMouseButton, down: bool) -> bool {
    match button {
        MacroMouseButton::Left => send_mouse(if down { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP }, 0, 0, 0),
        MacroMouseButton::Right => send_mouse(if down { MOUSEEVENTF_RIGHTDOWN } else { MOUSEEVENTF_RIGHTUP }, 0, 0, 0),
        MacroMouseButton::Middle => {
            send_mouse(if down { MOUSEEVENTF_MIDDLEDOWN } else { MOUSEEVENTF_MIDDLEUP }, 0, 0, 0)
        }
        MacroMouseButton::X1 => {
            send_mouse(if down { MOUSEEVENTF_XDOWN } else { MOUSEEVENTF_XUP }, 0, 0, XBUTTON1)
        }
        MacroMouseButton::X2 => {
            send_mouse(if down { MOUSEEVENTF_XDOWN } else { MOUSEEVENTF_XUP }, 0, 0, XBUTTON2)
        }
        MacroMouseButton::WheelUp => send_mouse(MOUSEEVENTF_WHEEL, 0, 0, 120u32),
        MacroMouseButton::WheelDown => send_mouse(MOUSEEVENTF_WHEEL, 0, 0, (-120i32) as u32),
    }
}

pub fn send_mouse_move(dx: i32, dy: i32) -> bool {
    send_mouse(MOUSEEVENTF_MOVE, dx, dy, 0)
}

pub fn send_action(action: &EmittedAction) {
    match action {
        EmittedAction::Key { key, down } => {
            send_key_name(key, *down);
        }
        EmittedAction::Mouse { button, down } => {
            send_mouse_button(*button, *down);
        }
        EmittedAction::Move { dx, dy } => {
            send_mouse_move(*dx, *dy);
        }
        EmittedAction::Pad { key, down, .. } => {
            // Pad rows only play through their keyboard fallback key.
            send_key_name(key, *down);
        }
    }
}
