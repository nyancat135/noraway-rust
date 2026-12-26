//! Linux input monitor: reads `/dev/input/event*` (evdev).
//!
//! It does two jobs:
//! * counts mouse and keyboard activity for the speed screen (live rate, gap,
//!   peak, total) and feeds the overlay show/hide key,
//! * lists the detected devices.
//!
//! Reading input devices needs the `input` group (or root). Without it the
//! monitor stays off and the screen says why.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use noraway_core::keymap::key_name_to_vk;
use noraway_core::types::*;

use crate::runtime::{Command, InputEvent, InputSource, Shared};

const O_NONBLOCK: i32 = 0o4000;

const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;

const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_WHEEL: u16 = 8;

/// Linux evdev key code -> key name (the names used by the core key map).
/// The codes follow the AT keyboard tables in <linux/input-event-codes.h>.
pub fn evdev_to_key_name(code: u16) -> Option<&'static str> {
    let name = match code {
        1 => "Escape", 2 => "1", 3 => "2", 4 => "3", 5 => "4", 6 => "5", 7 => "6", 8 => "7", 9 => "8",
        10 => "9", 11 => "0", 12 => "Minus", 13 => "Equal", 14 => "Backspace", 15 => "Tab", 16 => "Q",
        17 => "W", 18 => "E", 19 => "R", 20 => "T", 21 => "Y", 22 => "U", 23 => "I", 24 => "O", 25 => "P",
        26 => "BracketLeft", 27 => "BracketRight", 28 => "Enter", 29 => "Ctrl", 30 => "A", 31 => "S", 32 => "D",
        33 => "F", 34 => "G", 35 => "H", 36 => "J", 37 => "K", 38 => "L", 39 => "Semicolon", 40 => "Quote",
        41 => "Backquote", 42 => "Shift", 43 => "Backslash", 44 => "Z", 45 => "X", 46 => "C", 47 => "V", 48 => "B",
        49 => "N", 50 => "M", 51 => "Comma", 52 => "Period", 53 => "Slash", 55 => "Multiply", 56 => "Alt",
        57 => "Space", 58 => "CapsLock", 59 => "F1", 60 => "F2", 61 => "F3", 62 => "F4", 63 => "F5", 64 => "F6",
        65 => "F7", 66 => "F8", 67 => "F9", 68 => "F10", 69 => "NumLock", 70 => "ScrollLock", 71 => "Num7",
        72 => "Num8", 73 => "Num9", 74 => "Subtract", 75 => "Num4", 76 => "Num5", 77 => "Num6", 78 => "Add",
        79 => "Num1", 80 => "Num2", 81 => "Num3", 82 => "Num0", 83 => "Decimal", 87 => "F11", 88 => "F12",
        98 => "Divide", 99 => "PrintScreen", 102 => "Home", 103 => "Up", 104 => "PageUp", 105 => "Left",
        106 => "Right", 107 => "End", 108 => "Down", 109 => "PageDown", 110 => "Insert", 111 => "Delete",
        _ => return None,
    };
    Some(name)
}

const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_SIDE: u16 = 0x113;
const BTN_EXTRA: u16 = 0x114;

const KEY_A: u16 = 30;
const BTN_GAMEPAD: u16 = 0x130;

static RESET: AtomicBool = AtomicBool::new(false);

/// Called from "Reset stats".
pub fn reset_stats() {
    RESET.store(true, Ordering::SeqCst);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DevKind {
    Mouse,
    Keyboard,
    Pad,
}

impl DevKind {
    fn device_kind(self) -> DeviceKind {
        match self {
            DevKind::Mouse => DeviceKind::Mouse,
            DevKind::Keyboard => DeviceKind::Keyboard,
            DevKind::Pad => DeviceKind::Other,
        }
    }
}

struct Dev {
    index: usize,
    name: String,
    kind: DevKind,
    file: File,
    buf: Vec<u8>,
    active: bool,
}

impl Dev {
    fn read_events(&mut self) -> Vec<(u16, u16, i32)> {
        let mut tmp = [0u8; 24 * 32];
        match self.file.read(&mut tmp) {
            Ok(n) if n > 0 => self.buf.extend_from_slice(&tmp[..n]),
            _ => return Vec::new(),
        }
        let mut out = Vec::new();
        while self.buf.len() >= 24 {
            // struct input_event on 64-bit Linux: 16 bytes timeval + type + code + value.
            let ty = u16::from_ne_bytes([self.buf[16], self.buf[17]]);
            let code = u16::from_ne_bytes([self.buf[18], self.buf[19]]);
            let value = i32::from_ne_bytes([self.buf[20], self.buf[21], self.buf[22], self.buf[23]]);
            out.push((ty, code, value));
            self.buf.drain(..24);
        }
        out
    }
}

#[derive(Default)]
struct Rate {
    marks: VecDeque<f64>,
    total: u64,
    peak: u32,
}

impl Rate {
    fn hit(&mut self, now: f64) {
        self.marks.push_back(now);
        self.total += 1;
    }

    fn stat(&mut self, now: f64) -> RateStat {
        // Marks are stored in seconds of uptime.
        while let Some(&t) = self.marks.front() {
            if now - t > 1.0 {
                self.marks.pop_front();
            } else {
                break;
            }
        }
        let in_100 = self.marks.iter().filter(|&&t| now - t <= 0.1).count();
        let rate = (in_100 as f32) * 10.0;
        let peak = rate.round() as u32;
        if peak > self.peak {
            self.peak = peak;
        }
        let avg_gap_ms = if self.marks.len() >= 2 {
            let mut sum = 0.0;
            let mut n = 0usize;
            let mut prev: Option<f64> = None;
            for &t in self.marks.iter().rev().take(50) {
                if let Some(p) = prev {
                    sum += p - t;
                    n += 1;
                }
                prev = Some(t);
            }
            if n > 0 {
                Some(sum / n as f64 * 1000.0)
            } else {
                None
            }
        } else {
            None
        };
        RateStat {
            rate,
            avg_gap_ms,
            peak: self.peak,
            total: self.total,
            last_event_at: self.marks.back().copied(),
        }
    }
}

struct Monitor {
    devs: Vec<Dev>,
    paths: Vec<String>,
    mouse: Rate,
    keys: Rate,
    start: Instant,
}

impl Monitor {
    fn new() -> Self {
        Self {
            devs: Vec::new(),
            paths: Vec::new(),
            mouse: Rate::default(),
            keys: Rate::default(),
            start: Instant::now(),
        }
    }

    fn scan(&mut self) {
        let Ok(entries) = fs::read_dir("/dev/input") else {
            return;
        };
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with("event"))
            .collect();
        names.sort();
        for ev in names {
            let path = format!("/dev/input/{ev}");
            if self.paths.contains(&path) {
                continue;
            }
            let name = sysfs_attr(&ev, "name").unwrap_or_else(|| "Unknown input device".to_string());
            let caps_ev = sysfs_attr(&ev, "capabilities/ev").unwrap_or_default();
            let caps_key = sysfs_attr(&ev, "capabilities/key").unwrap_or_default();
            let caps_rel = sysfs_attr(&ev, "capabilities/rel").unwrap_or_default();
            let Some(kind) = classify(&caps_ev, &caps_key, &caps_rel) else {
                continue;
            };
            let Ok(file) = OpenOptions::new()
                .read(true)
                .custom_flags(O_NONBLOCK)
                .open(&path)
            else {
                continue;
            };
            self.paths.push(path);
            let index = self.devs.len();
            self.devs.push(Dev {
                index,
                name,
                kind,
                file,
                buf: Vec::new(),
                active: false,
            });
        }
    }

    fn dispatch(&mut self, idx: usize, ty: u16, code: u16, value: i32, tx: &Sender<Command>, now: f64) {
        let kind = self.devs[idx].kind;
        match kind {
            DevKind::Mouse => match ty {
                EV_REL => {
                    if code == REL_X || code == REL_Y {
                        self.mouse.hit(now);
                    } else if code == REL_WHEEL && value != 0 {
                        self.mouse.hit(now);
                    }
                }
                EV_KEY => {
                    if let Some(name) = mouse_button_name(code) {
                        if value == 0 || value == 1 {
                            self.mouse.hit(now);
                            self.devs[idx].active = true;
                            let _ = tx.send(Command::Input(InputEvent::Mouse {
                                name: name.to_string(),
                                down: value == 1,
                            }));
                        }
                    }
                }
                _ => {}
            },
            DevKind::Keyboard => {
                if ty == EV_KEY && value != 2 {
                    self.keys.hit(now);
                    self.devs[idx].active = true;
                    if let Some(name) = evdev_to_key_name(code) {
                        if let Some(vk) = key_name_to_vk(name) {
                            let _ = tx.send(Command::Input(InputEvent::Key { vk, down: value == 1 }));
                        }
                    }
                }
            }
            // Controllers are listed as devices; button events are not used here.
            DevKind::Pad => {}
        }
    }

    fn publish(&mut self, shared: &Arc<Mutex<Shared>>) {
        let now = self.start.elapsed().as_secs_f64();
        let mouse = self.mouse.stat(now);
        let keys = self.keys.stat(now);
        // Marks are in seconds of uptime; report the idle time in milliseconds.
        let mouse_idle_ms = mouse.last_event_at.map(|t| ((now - t) * 1000.0).max(0.0));
        let devices: Vec<InputDevice> = self
            .devs
            .iter()
            .map(|d| InputDevice {
                index: d.index,
                kind: d.kind.device_kind(),
                name: d.name.clone(),
                active: d.active,
            })
            .collect();
        let has_input = !self.devs.is_empty();
        let error = if has_input {
            None
        } else {
            Some(
                "No readable input devices. On Linux, add your user to the 'input' group (sudo usermod -aG input $USER), log in again, then restart Noraway."
                    .to_string(),
            )
        };
        if let Ok(mut s) = shared.lock() {
            s.monitor.source = if has_input {
                InputSource::RawInput
            } else {
                InputSource::None
            };
            s.monitor.helper_connected = has_input;
            s.monitor.helper_error = error;
            s.monitor.mouse = mouse;
            s.monitor.keyboard = keys;
            s.monitor.mouse_idle_ms = mouse_idle_ms;
            s.monitor.devices = devices;
        }
    }
}

fn sysfs_attr(event: &str, attr: &str) -> Option<String> {
    fs::read_to_string(format!("/sys/class/input/{event}/device/{attr}"))
        .ok()
        .map(|s| s.trim().to_string())
}

/// True when the hex bit mask text from sysfs has `bit` set.
fn cap_has(caps: &str, bit: u32) -> bool {
    let idx = (bit / 64) as usize;
    let Some(word) = caps.split_whitespace().nth(idx) else {
        return false;
    };
    let Ok(value) = u64::from_str_radix(word, 16) else {
        return false;
    };
    (value >> (bit % 64)) & 1 == 1
}

fn classify(caps_ev: &str, caps_key: &str, caps_rel: &str) -> Option<DevKind> {
    if !cap_has(caps_ev, EV_KEY as u32) {
        return None;
    }
    if cap_has(caps_key, BTN_GAMEPAD as u32) {
        return Some(DevKind::Pad);
    }
    if cap_has(caps_key, BTN_LEFT as u32) && cap_has(caps_rel, REL_X as u32) && cap_has(caps_rel, REL_Y as u32) {
        return Some(DevKind::Mouse);
    }
    if cap_has(caps_key, KEY_A as u32) {
        return Some(DevKind::Keyboard);
    }
    None
}

fn mouse_button_name(code: u16) -> Option<&'static str> {
    match code {
        BTN_LEFT => Some("left"),
        BTN_RIGHT => Some("right"),
        BTN_MIDDLE => Some("middle"),
        BTN_SIDE => Some("x1"),
        BTN_EXTRA => Some("x2"),
        _ => None,
    }
}

pub fn spawn(shared: Arc<Mutex<Shared>>, tx: Sender<Command>) {
    let _ = thread::Builder::new()
        .name("noraway-evdev".to_string())
        .spawn(move || run(shared, tx));
}

fn run(shared: Arc<Mutex<Shared>>, tx: Sender<Command>) {
    let mut mon = Monitor::new();
    mon.scan();
    let mut last_scan = Instant::now();
    let mut last_publish = Instant::now() - Duration::from_secs(10);
    loop {
        if last_scan.elapsed() >= Duration::from_millis(1500) {
            mon.scan();
            last_scan = Instant::now();
        }
        if RESET.swap(false, Ordering::SeqCst) {
            mon.mouse = Rate::default();
            mon.keys = Rate::default();
        }
        let now = mon.start.elapsed().as_secs_f64();
        for i in 0..mon.devs.len() {
            let events = mon.devs[i].read_events();
            for (ty, code, value) in events {
                mon.dispatch(i, ty, code, value, &tx, now);
            }
        }
        if last_publish.elapsed() >= Duration::from_millis(100) {
            mon.publish(&shared);
            last_publish = Instant::now();
        }
        thread::sleep(Duration::from_millis(4));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_words_are_read_low_word_first() {
        // "120013 0 0 0" -> EV_KEY (bit 1) is set, EV_REL (bit 2) is not.
        assert!(cap_has("2", EV_KEY as u32));
        assert!(!cap_has("2", EV_REL as u32));
        // bit 304 (BTN_GAMEPAD) is word 4, bit 48: 1 << 48.
        let caps = "0 0 0 0 1000000000000";
        assert!(cap_has(caps, BTN_GAMEPAD as u32));
        assert!(!cap_has(caps, 305));
        assert!(!cap_has("", 1));
    }

    #[test]
    fn kinds_are_classified_from_capabilities() {
        // mouse: EV_KEY | EV_REL, key has BTN_LEFT (272 -> word 4, bit 16: 0x10000)
        let ev = "3";
        let rel = "3";
        let key = "0 0 0 0 10000";
        assert!(matches!(classify(ev, key, rel), Some(DevKind::Mouse)));
        // keyboard: EV_KEY, key has KEY_A (30)
        let key = "40000000";
        assert!(matches!(classify("2", key, "0"), Some(DevKind::Keyboard)));
        // pad: BTN_GAMEPAD (304 -> word 4, bit 48: 0x1000000000000)
        assert!(matches!(classify("3", "0 0 0 0 1000000000000", "0"), Some(DevKind::Pad)));
        // a device without keys is ignored
        assert!(classify("2", "0", "0").is_none());
    }

    #[test]
    fn mouse_buttons_map_to_core_names() {
        assert_eq!(mouse_button_name(BTN_LEFT), Some("left"));
        assert_eq!(mouse_button_name(BTN_SIDE), Some("x1"));
        assert_eq!(mouse_button_name(BTN_EXTRA), Some("x2"));
        assert_eq!(mouse_button_name(0x999), None);
    }

    #[test]
    fn evdev_codes_map_to_key_names() {
        assert_eq!(evdev_to_key_name(30), Some("A"));
        assert_eq!(evdev_to_key_name(66), Some("F8"));
        assert_eq!(evdev_to_key_name(0x2ff), None);
    }

    #[test]
    fn rate_counts_reports_in_the_last_second() {
        let mut r = Rate::default();
        for i in 0..10 {
            r.hit(i as f64 * 0.01);
        }
        let s = r.stat(0.1);
        assert_eq!(s.total, 10);
        assert!(s.rate >= 100.0);
        assert!(s.avg_gap_ms.is_some());
        assert!(s.peak >= 100);
        // after two seconds the marks are dropped
        let s = r.stat(3.0);
        assert_eq!(s.rate, 0.0);
        assert_eq!(s.total, 10);
    }
}
