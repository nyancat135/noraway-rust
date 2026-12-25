//! Read-only system load numbers for the Tools tab (Linux: /proc).
//!
//! Reads CPU load, memory use, Noraway's own memory and uptime. Nothing is
//! changed and no other process is read beyond the system totals.

use std::sync::Mutex;

use noraway_core::tools::{CpuTimes, SystemSnapshot};

static PREV: Mutex<Option<CpuTimes>> = Mutex::new(None);

fn cpu_times() -> Option<CpuTimes> {
    let text = std::fs::read_to_string("/proc/stat").ok()?;
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    // user, nice, system, idle, iowait, irq, softirq, steal
    let nums: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let take = nums.len().min(8);
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    let total: u64 = nums[..take].iter().sum();
    Some(CpuTimes { idle, total })
}

fn meminfo() -> (u64, u64) {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return (0, 0);
    };
    let value = |key: &str| -> Option<u64> {
        text.lines()
            .find(|l| l.starts_with(key))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
    };
    let Some(total_kb) = value("MemTotal:") else {
        return (0, 0);
    };
    let avail_kb = value("MemAvailable:").or_else(|| value("MemFree:")).unwrap_or(0);
    let used_kb = total_kb.saturating_sub(avail_kb);
    (used_kb / 1024, total_kb / 1024)
}

fn own_mem_mb() -> u64 {
    let Ok(text) = std::fs::read_to_string("/proc/self/statm") else {
        return 0;
    };
    let resident_pages: u64 = text
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    resident_pages * 4096 / (1024 * 1024)
}

fn uptime_secs() -> u64 {
    let Ok(text) = std::fs::read_to_string("/proc/uptime") else {
        return 0;
    };
    text.split_whitespace()
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v as u64)
        .unwrap_or(0)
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
    let (used, total) = meminfo();
    snap.mem_used_mb = used;
    snap.mem_total_mb = total;
    snap.own_mem_mb = own_mem_mb();
    snap.uptime_secs = uptime_secs();
    snap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_snapshot_reads_real_numbers() {
        let first = snapshot();
        assert!(first.cpu_cores >= 1);
        assert!(first.mem_total_mb > 0);
        assert!(first.mem_used_mb <= first.mem_total_mb);
        assert!(first.own_mem_mb > 0);
        let second = snapshot();
        assert!(second.cpu_percent.map(|v| (0.0..=100.0).contains(&v)).unwrap_or(true));
        assert!((second.uptime_secs as i64 - first.uptime_secs as i64).abs() < 5);
    }
}
