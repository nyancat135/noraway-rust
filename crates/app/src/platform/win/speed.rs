//! App-side input speed profile: 1 ms timer period, High process priority and
//! a 0 ms input filter window. Everything here is put back when switched off
//! or when the app quits.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use noraway_core::types::{FILTER_OPTIMIZED_MS, FILTER_SAVED_MS, SpeedStatus};
use windows::Win32::Foundation::GetLastError;
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetPriorityClass, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_CREATION_FLAGS,
    SetPriorityClass,
};
use windows::core::{s, w};

use super::FILTER_MS;
use crate::runtime::Shared;

pub struct SpeedCtl {
    held_period: Option<u32>,
}

impl SpeedCtl {
    pub fn new() -> Self {
        Self { held_period: None }
    }

    /// Apply (or revert) the speed profile. Returns what is true right now.
    pub fn apply(&mut self, optimize: bool, shared: &Arc<Mutex<Shared>>) -> SpeedStatus {
        if optimize {
            unsafe {
                let _ = timeBeginPeriod(1);
            }
            self.held_period = Some(1);
            FILTER_MS.store(FILTER_OPTIMIZED_MS, Ordering::SeqCst);
            let priority = set_own_priority(true);
            let res = query_timer_resolution();
            let status = SpeedStatus {
                optimized: true,
                applied: true,
                timer_period_ms: Some(1),
                timer_resolution_ms: res,
                priority,
                filter_ms: FILTER_OPTIMIZED_MS,
                note: "Timer period, priority and input filter are set by Noraway.".to_string(),
            };
            if let Ok(mut s) = shared.lock() {
                s.speed = status.clone();
            }
            status
        } else {
            self.restore();
            let res = query_timer_resolution();
            let status = SpeedStatus {
                optimized: false,
                applied: false,
                timer_period_ms: None,
                timer_resolution_ms: res,
                priority: "Normal".to_string(),
                filter_ms: FILTER_SAVED_MS,
                note: "Timer period, priority and input filter are back at their saved values.".to_string(),
            };
            if let Ok(mut s) = shared.lock() {
                s.speed = status.clone();
            }
            status
        }
    }

    /// Put back everything that `apply(true)` changed.
    pub fn restore(&mut self) {
        if let Some(period) = self.held_period.take() {
            unsafe {
                let _ = timeEndPeriod(period);
            }
        }
        FILTER_MS.store(FILTER_SAVED_MS, Ordering::SeqCst);
        let _ = set_own_priority(false);
    }
}

/// Set the priority class of this process. Returns the class name it has now.
fn set_own_priority(high: bool) -> String {
    unsafe {
        let proc = GetCurrentProcess();
        let want: PROCESS_CREATION_FLAGS = if high { HIGH_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
        if SetPriorityClass(proc, want).is_err() {
            let err = GetLastError().0;
            eprintln!("[noraway] SetPriorityClass failed: {err}");
        }
        let now = GetPriorityClass(proc);
        if now == HIGH_PRIORITY_CLASS.0 {
            "High".to_string()
        } else if now == NORMAL_PRIORITY_CLASS.0 {
            "Normal".to_string()
        } else {
            format!("0x{now:x}")
        }
    }
}

/// Ask the kernel for the current system timer resolution in milliseconds.
/// This is a read-only query. Returns `None` if the call is not available.
pub fn query_timer_resolution() -> Option<f32> {
    unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let proc = GetProcAddress(ntdll, s!("NtQueryTimerResolution"))?;
        let f: unsafe extern "system" fn(*mut u32, *mut u32, *mut u32) -> i32 = std::mem::transmute(proc);
        let (mut coarse, mut fine, mut current) = (0u32, 0u32, 0u32);
        let status = f(&mut coarse, &mut fine, &mut current);
        if status == 0 && current > 0 {
            Some(current as f32 / 10_000.0)
        } else {
            None
        }
    }
}
