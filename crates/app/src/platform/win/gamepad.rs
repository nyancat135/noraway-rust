//! XInput gamepad polling.
//!
//! The Electron app reads controllers through the browser Gamepad API. In this
//! Rust build the controller input comes from XInput (xinput1_4.dll, with
//! xinput1_3.dll and xinput9_1_0.dll as fallbacks), so Xbox-compatible pads
//! work natively and show live numbers in the "Xbox" row. XInput cannot report
//! DualShock / DualSense or Switch pads as their own family, so those rows
//! stay Offline and say so.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use noraway_core::clock::{Clock, RealClock};
use noraway_core::pad_health::{battery_label, stick_axis, trigger_fraction};
use noraway_core::types::PadButton;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::w;

use crate::runtime::{GamepadsState, PadFamilyStat, PadLive, Shared};

static RESET: AtomicBool = AtomicBool::new(false);

/// Ask the gamepad thread to clear its counters.
pub fn reset_stats() {
    RESET.store(true, Ordering::SeqCst);
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputState {
    packet: u32,
    gamepad: XInputGamepad,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputBattery {
    battery_type: u8,
    battery_level: u8,
}

type FnXInputGetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
type FnXInputGetBattery = unsafe extern "system" fn(u32, u8, *mut XInputBattery) -> u32;

fn load_xinput() -> Option<(FnXInputGetState, Option<FnXInputGetBattery>)> {
    for dll in [w!("xinput1_4.dll"), w!("xinput1_3.dll"), w!("xinput9_1_0.dll")] {
        unsafe {
            let module = match LoadLibraryW(dll) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if let Some(proc) = GetProcAddress(module, windows::core::s!("XInputGetState")) {
                let f: FnXInputGetState = std::mem::transmute(proc);
                let battery = GetProcAddress(module, windows::core::s!("XInputGetBatteryInformation"))
                    .map(|p| std::mem::transmute::<unsafe extern "system" fn() -> isize, FnXInputGetBattery>(p));
                return Some((f, battery));
            }
        }
    }
    None
}

/// XInput button bit -> pad button. Triggers are handled separately.
const BUTTONS: [(u16, PadButton); 14] = [
    (0x0001, PadButton::Up),
    (0x0002, PadButton::Down),
    (0x0004, PadButton::Left),
    (0x0008, PadButton::Right),
    (0x0010, PadButton::Start),
    (0x0020, PadButton::Back),
    (0x0040, PadButton::Ls),
    (0x0080, PadButton::Rs),
    (0x0100, PadButton::Lb),
    (0x0200, PadButton::Rb),
    (0x1000, PadButton::A),
    (0x2000, PadButton::B),
    (0x4000, PadButton::X),
    (0x8000, PadButton::Y),
];

fn idx(button: PadButton) -> usize {
    PadButton::ALL.iter().position(|b| *b == button).unwrap_or(0)
}

/// One XInput slot: 16 button bits plus raw sticks and triggers.
#[derive(Clone, Copy, Default)]
struct RawPad {
    pressed: [bool; 16],
    left_trigger: u8,
    right_trigger: u8,
    lx: i16,
    ly: i16,
    rx: i16,
    ry: i16,
}

/// Read one slot into a full 16-button state and the raw stick values.
unsafe fn read_pad(get_state: FnXInputGetState, slot: u32) -> Option<RawPad> {
    let mut state = XInputState::default();
    if unsafe { get_state(slot, &mut state) } != 0 {
        return None;
    }
    let mut pressed = [false; 16];
    for (bit, button) in BUTTONS {
        pressed[idx(button)] = state.gamepad.buttons & bit != 0;
    }
    pressed[idx(PadButton::Lt)] = state.gamepad.left_trigger > 128;
    pressed[idx(PadButton::Rt)] = state.gamepad.right_trigger > 128;
    Some(RawPad {
        pressed,
        left_trigger: state.gamepad.left_trigger,
        right_trigger: state.gamepad.right_trigger,
        lx: state.gamepad.thumb_lx,
        ly: state.gamepad.thumb_ly,
        rx: state.gamepad.thumb_rx,
        ry: state.gamepad.thumb_ry,
    })
}

struct Tracker {
    pressed: [bool; 16],
    recent: Vec<f64>,
    total: u64,
    peak: u32,
    last_event: Option<f64>,
}

impl Tracker {
    fn new() -> Self {
        Self {
            pressed: [false; 16],
            recent: Vec::new(),
            total: 0,
            peak: 0,
            last_event: None,
        }
    }

    fn note(&mut self, now: f64) {
        self.recent.push(now);
        self.total += 1;
        self.last_event = Some(now);
    }

    fn stat(&mut self, now: f64, connected: bool) -> PadFamilyStat {
        self.recent.retain(|t| now - *t <= 1000.0);
        let rate = self.recent.len() as u32;
        self.peak = self.peak.max(rate);
        let avg_gap = if self.recent.len() >= 2 {
            Some((self.recent[self.recent.len() - 1] - self.recent[0]) / (self.recent.len() - 1) as f64)
        } else {
            None
        };
        PadFamilyStat {
            connected,
            rate: rate as f32,
            avg_gap_ms: avg_gap,
            peak: self.peak,
            total: self.total,
            last_event_at: self.last_event,
        }
    }
}

pub fn spawn(shared: Arc<Mutex<Shared>>) {
    let _ = thread::Builder::new()
        .name("noraway-gamepad".to_string())
        .spawn(move || run(shared));
}

fn report(shared: &Arc<Mutex<Shared>>, pads: Vec<String>, xbox: PadFamilyStat, playstation: PadFamilyStat) {
    if let Ok(mut s) = shared.lock() {
        s.gamepads = GamepadsState {
            supported: true,
            pads,
            xbox,
            playstation,
            pad: None,
        };
    }
}

fn run(shared: Arc<Mutex<Shared>>) {
    let Some((get_state, get_battery)) = load_xinput() else {
        report(&shared, Vec::new(), PadFamilyStat::default(), PadFamilyStat::default());
        return;
    };
    let clock = RealClock::new();
    let mut xbox = Tracker::new();
    let mut ps = Tracker::new();
    let mut battery_text = String::new();
    let mut battery_tick: u32 = 0;

    loop {
        if RESET.swap(false, Ordering::SeqCst) {
            xbox = Tracker::new();
            ps = Tracker::new();
        }
        // Poll all four slots; the first connected pad drives buttons and stats.
        let mut pads: Vec<String> = Vec::new();
        let mut first: Option<(u32, RawPad)> = None;
        for slot in 0..4u32 {
            if let Some(raw) = unsafe { read_pad(get_state, slot) } {
                pads.push(format!("Xbox controller (XInput slot {})", slot + 1));
                if first.is_none() {
                    first = Some((slot, raw));
                }
            }
        }
        // Battery: ask every ~2 seconds (125 polls of 16 ms) or when the pad connects.
        if battery_tick == 0 {
            battery_text = match (first.as_ref(), get_battery) {
                (Some((slot, _)), Some(f)) => {
                    let mut b = XInputBattery::default();
                    if unsafe { f(*slot, 0, &mut b) } == 0 {
                        battery_label(b.battery_type, b.battery_level)
                    } else {
                        String::new()
                    }
                }
                _ => String::new(),
            };
        }
        battery_tick = (battery_tick + 1) % 125;
        let now = clock.now_ms();
        let current = first.as_ref().map(|(_, r)| r.pressed).unwrap_or([false; 16]);
        for i in 0..PadButton::ALL.len() {
            if current[i] != xbox.pressed[i] {
                if current[i] {
                    xbox.note(now);
                }
                xbox.pressed[i] = current[i];
            }
        }
        let xbox_stat = xbox.stat(now, first.is_some());
        let ps_stat = ps.stat(now, false);
        let live = first.as_ref().map(|(slot, r)| PadLive {
            name: format!("Xbox controller (XInput slot {})", slot + 1),
            buttons: PadButton::ALL
                .iter()
                .enumerate()
                .filter(|(i, _)| r.pressed[*i])
                .map(|(_, b)| *b)
                .collect(),
            left_x: stick_axis(r.lx),
            left_y: stick_axis(r.ly),
            right_x: stick_axis(r.rx),
            right_y: stick_axis(r.ry),
            left_trigger: trigger_fraction(r.left_trigger),
            right_trigger: trigger_fraction(r.right_trigger),
            battery: battery_text.clone(),
        });

        if let Ok(mut s) = shared.lock() {
            s.gamepads = GamepadsState {
                supported: true,
                pads,
                xbox: xbox_stat,
                playstation: ps_stat,
                pad: live,
            };
        }
        thread::sleep(Duration::from_millis(16));
    }
}
