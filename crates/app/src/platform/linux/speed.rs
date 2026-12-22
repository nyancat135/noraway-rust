//! Linux speed profile. Only the process priority is real on Linux: the
//! Windows timer period (`timeBeginPeriod`) and the 0 ms input filter do not
//! exist here, so they are left alone and the screen says so.

use std::sync::{Arc, Mutex};

use noraway_core::types::{FILTER_SAVED_MS, SpeedStatus};

use super::input;
use crate::runtime::Shared;

const PRIO_PROCESS: i32 = 0;

unsafe extern "C" {
    fn setpriority(which: i32, who: u32, prio: i32) -> i32;
    fn getpriority(which: i32, who: u32) -> i32;
}

pub struct SpeedCtl {
    raised: bool,
}

impl SpeedCtl {
    pub fn new() -> Self {
        Self { raised: false }
    }

    /// Apply (or revert) the speed profile. Returns what is true right now.
    pub fn apply(&mut self, optimize: bool, shared: &Arc<Mutex<Shared>>) -> SpeedStatus {
        let priority = set_own_priority(optimize);
        if optimize && priority == "High" {
            self.raised = true;
        }
        if !optimize {
            self.raised = false;
        }
        let mut note = if optimize {
            if priority == "High" {
                "Linux: Noraway raised its own process priority (nice -10). The 1 ms timer period and the 0 ms input filter are Windows only, so they were not changed.".to_string()
            } else {
                "Linux: the system refused the higher priority for Noraway (normal users cannot lower nice by more than a little). The 1 ms timer period and the 0 ms input filter are Windows only, so they were not changed.".to_string()
            }
        } else {
            "Linux: process priority is back at Normal. The timer period and the input filter are Windows only.".to_string()
        };
        if let Some(hint) = input::access_hint() {
            note.push(' ');
            note.push_str(&hint);
        }
        let status = SpeedStatus {
            optimized: optimize,
            applied: optimize && priority == "High",
            timer_period_ms: None,
            timer_resolution_ms: None,
            priority,
            filter_ms: FILTER_SAVED_MS,
            note,
        };
        if let Ok(mut s) = shared.lock() {
            s.speed = status.clone();
        }
        status
    }

    /// Put back everything `apply(true)` changed.
    pub fn restore(&mut self) {
        if self.raised {
            set_own_priority(false);
            self.raised = false;
        }
    }
}

/// Try to set the priority of this process (nice -10 when high, 0 when
/// normal) and return the name of the priority it has now.
fn set_own_priority(high: bool) -> String {
    let want = if high { -10 } else { 0 };
    unsafe {
        let _ = setpriority(PRIO_PROCESS, 0, want);
    }
    let now = unsafe { getpriority(PRIO_PROCESS, 0) };
    if now <= -1 {
        "High".to_string()
    } else if now == 0 {
        "Normal".to_string()
    } else {
        "Below normal".to_string()
    }
}
