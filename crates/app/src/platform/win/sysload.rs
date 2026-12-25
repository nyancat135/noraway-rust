//! Read-only system load numbers for the Tools tab (Windows counters).

use std::sync::Mutex;

use noraway_core::tools::{CpuTimes, SystemSnapshot};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetSystemTimes};

static PREV: Mutex<Option<CpuTimes>> = Mutex::new(None);

fn filetime(v: FILETIME) -> u64 {
    ((v.dwHighDateTime as u64) << 32) | v.dwLowDateTime as u64
}

fn cpu_times() -> Option<CpuTimes> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()? };
    // Kernel time includes idle time, so total = kernel + user.
    Some(CpuTimes {
        idle: filetime(idle),
        total: filetime(kernel) + filetime(user),
    })
}

fn own_memory_mb() -> u64 {
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    if ok.is_ok() {
        (counters.WorkingSetSize / (1024 * 1024)) as u64
    } else {
        0
    }
}

/// Local day text ("YYYY-MM-DD") from the Windows clock.
pub fn local_day() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// Read CPU load, memory, Noraway's own memory and uptime. The first call
/// only stores the CPU counters; the CPU value arrives with the next call.
pub fn snapshot() -> SystemSnapshot {
    let mut snap = SystemSnapshot {
        cpu_cores: std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(0),
        ..Default::default()
    };
    if let Some(cur) = cpu_times() {
        if let Ok(mut guard) = PREV.lock() {
            if let Some(prev) = *guard {
                snap.cpu_percent = CpuTimes::load_percent(prev, cur);
            }
            *guard = Some(cur);
        }
    }
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
        snap.mem_total_mb = mem.ullTotalPhys / (1024 * 1024);
        snap.mem_used_mb = mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys) / (1024 * 1024);
    }
    snap.own_mem_mb = own_memory_mb();
    snap.uptime_secs = unsafe { GetTickCount64() } / 1000;
    snap
}
