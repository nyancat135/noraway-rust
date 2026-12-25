//! XInput gamepad button-rate polling for the Device activity table on the
//! Noraway speed screen.
//!
//! Rust build the controller buttons come from XInput (xinput1_4.dll, with
//! xinput1_3.dll and xinput9_1_0.dll as fallbacks), so Xbox-compatible pads
//! work natively and show a live button rate in the "Xbox" row. XInput cannot
//! report DualShock / DualSense or Switch pads as their own family, so the
//! PlayStation row stays Offline and says so.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use noraway_core::clock::{Clock, RealClock};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::w;

use crate::runtime::{GamepadsState, PadFamilyStat, Shared};

static RESET: AtomicBool = AtomicBool::new(false);

/// Ask the gamepad thread to clear its counters.
pub fn reset_stats() {
    RESET.store(true, Ordering::SeqCst);
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
#[allow(dead_code)]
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

type FnXInputGetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

fn load_xinput() -> Option<FnXInputGetState> {
    for dll in [w!("xinput1_4.dll"), w!("xinput1_3.dll"), w!("xinput9_1_0.dll")] {
        unsafe {
            let module = match LoadLibraryW(dll) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if let Some(proc) = GetProcAddress(module, windows::core::s!("XInputGetState")) {
                let f: FnXInputGetState = std::mem::transmute(proc);
                return Some(f);
            }
        }
    }
    None
}

/// XInput button bit for each counted button; entries 6 and 7 are the
/// triggers (LT, RT) and are read from the trigger values instead.
const BUTTON_BITS: [u16; 16] = [
    0x1000, // A
    0x2000, // B
    0x4000, // X
    0x8000, // Y
    0x0100, // LB
    0x0200, // RB
    0,      // LT
    0,      // RT
    0x0020, // Back
    0x0010, // Start
    0x0040, // LS
    0x0080, // RS
    0x0001, // D-pad up
    0x0002, // D-pad down
    0x0004, // D-pad left
    0x0008, // D-pad right
];

/// Read one XInput slot: the 16 button and trigger states.
unsafe fn read_buttons(get_state: FnXInputGetState, slot: u32) -> Option<[bool; 16]> {
    let mut state = XInputState::default();
    if unsafe { get_state(slot, &mut state) } != 0 {
        return None;
    }
    let g = state.gamepad;
    let mut pressed = [false; 16];
    for (i, bits) in BUTTON_BITS.iter().enumerate() {
        pressed[i] = g.buttons & *bits != 0;
    }
    pressed[6] = g.left_trigger > 128;
    pressed[7] = g.right_trigger > 128;
    Some(pressed)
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

fn report(shared: &Arc<Mutex<Shared>>, xbox: PadFamilyStat, playstation: PadFamilyStat) {
    if let Ok(mut s) = shared.lock() {
        s.gamepads = GamepadsState { xbox, playstation };
    }
}

fn run(shared: Arc<Mutex<Shared>>) {
    let Some(get_state) = load_xinput() else {
        report(&shared, PadFamilyStat::default(), PadFamilyStat::default());
        return;
    };
    let clock = RealClock::new();
    let mut xbox = Tracker::new();
    let mut ps = Tracker::new();

    loop {
        if RESET.swap(false, Ordering::SeqCst) {
            xbox = Tracker::new();
            ps = Tracker::new();
        }
        // Poll all four slots; the first connected pad drives the rate.
        let mut first: Option<[bool; 16]> = None;
        for slot in 0..4u32 {
            if let Some(pressed) = unsafe { read_buttons(get_state, slot) } {
                if first.is_none() {
                    first = Some(pressed);
                }
            }
        }
        let now = clock.now_ms();
        let current = first.unwrap_or([false; 16]);
        for i in 0..current.len() {
            if current[i] != xbox.pressed[i] {
                if current[i] {
                    xbox.note(now);
                }
                xbox.pressed[i] = current[i];
            }
        }
        let xbox_stat = xbox.stat(now, first.is_some());
        let ps_stat = ps.stat(now, false);
        report(&shared, xbox_stat, ps_stat);
        thread::sleep(Duration::from_millis(16));
    }
}
