//! System-level optimizer actions, based on the ideas of the open-source
//! OpenGameBoost project (MIT license), written fresh for Noraway.
//!
//! What it can change while a game runs, each one optional and off by default:
//! * suspend helper apps the user ticked (Explorer, web browsers, game
//!   launchers) with NtSuspendProcess, and resume them with NtResumeProcess;
//! * trim unused memory once with EmptyWorkingSet on a safe set of processes;
//! * switch Windows to the High performance power plan with `powercfg` and put
//!   the old plan back after (the PC kind, laptop or desktop, is detected from
//!   the battery and shown on screen);
//! * lower TCP delay (TcpNoDelay / TcpAckFrequency = 1), disable NetBIOS over
//!   TCP/IP and disable LLMNR, each as its own switch, with the old registry
//!   values saved and put back.
//!
//! Hard rules: no game file, game config or game registry key is touched; no
//! anti-cheat process is ever suspended, trimmed or changed; helper programs
//! are only suspended if they are in the visible list of helper apps.
//! Everything is put back when the game closes, the switch goes off, Noraway
//! quits, or on the next start after a crash (the backup is saved to
//! `optimizer-system-backup.json` in the Noraway data folder).

use std::os::windows::process::CommandExt;
use std::process::Command;

use noraway_core::optimizer::{
    format_plan_for_powercfg, helper_app_for_exe, is_anticheat_process, normalize_plan_guid,
    parse_powercfg_guid, pc_kind_label, trim_pids, ProcessEntry, ERROR_ACCESS_DENIED,
    POWER_PLAN_HIGH_PERFORMANCE,
};
use noraway_core::state::{load_system_backup, save_system_backup};
use noraway_core::types::*;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, KEY_WOW64_64KEY, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteValueW,
    RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::{PCSTR, PCWSTR, PWSTR, s, w};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
const PROCESS_SET_QUOTA: u32 = 0x0100;
const KEY_READ_WOW: REG_SAM_FLAGS = REG_SAM_FLAGS(KEY_READ.0 | KEY_WOW64_64KEY.0);
const KEY_SET_WOW: REG_SAM_FLAGS = REG_SAM_FLAGS(KEY_SET_VALUE.0 | KEY_WOW64_64KEY.0);

/// What the active games ask the system-level optimizer to do right now.
#[derive(Clone, Debug, Default)]
pub struct SystemDesired {
    /// Lower-case exe names of the helper apps the user ticked for an active game.
    pub helper_exes: Vec<String>,
    pub power_plan: bool,
    pub net_tcp: bool,
    pub net_netbios: bool,
    pub net_llmnr: bool,
}

// ---------- powercfg ----------

fn run_powercfg(args: &[&str]) -> Result<String, u32> {
    let output = Command::new("powercfg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|_| 2u32)?;
    if output.status.success() {
        let mut text = String::from_utf8_lossy(&output.stdout).to_string();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        Ok(text)
    } else {
        Err(output.status.code().unwrap_or(1) as u32)
    }
}

/// Hex GUID of the active Windows power plan (read with `powercfg /getactivescheme`).
pub fn active_power_plan() -> Option<String> {
    run_powercfg(&["/getactivescheme"]).ok().and_then(|t| parse_powercfg_guid(&t))
}

fn set_power_plan(hex: &str) -> Result<(), u32> {
    let dashed = format_plan_for_powercfg(hex).ok_or(87u32)?;
    run_powercfg(&["/setactive", &dashed]).map(|_| ())
}

/// Put a saved plan GUID back (used by the legacy per-game crash record too).
pub(super) fn restore_power_plan_hex(hex: &str) -> Result<(), u32> {
    let clean = normalize_plan_guid(hex);
    if clean.len() != 32 {
        return Err(87);
    }
    set_power_plan(&clean)
}

fn detect_pc_kind() -> &'static str {
    unsafe {
        let mut status = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut status).is_ok() {
            let flag = status.BatteryFlag;
            let has_battery = flag != 0 && flag != 128 && flag != 255;
            return pc_kind_label(has_battery);
        }
    }
    "Desktop"
}

// ---------- registry helpers (DWORD values under HKLM) ----------

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reg_read_dword(path: &str, name: &str) -> Option<u32> {
    let sub = wide(path);
    let val = wide(name);
    unsafe {
        let mut key = HKEY::default();
        let rc = RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(sub.as_ptr()), None, KEY_READ_WOW, &mut key);
        if rc.0 != 0 {
            return None;
        }
        let mut ty = REG_VALUE_TYPE(0);
        let mut data = 0u32;
        let mut size = 4u32;
        let rc = RegQueryValueExW(
            key,
            PCWSTR(val.as_ptr()),
            None,
            Some(&mut ty),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        if rc.0 == 0 && ty == REG_DWORD && size == 4 {
            Some(data)
        } else {
            None
        }
    }
}

fn reg_write_dword(path: &str, name: &str, value: u32) -> Result<(), u32> {
    let sub = wide(path);
    let val = wide(name);
    unsafe {
        let mut key = HKEY::default();
        let rc = RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(sub.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_WOW,
            None,
            &mut key,
            None,
        );
        if rc.0 != 0 {
            return Err(rc.0);
        }
        let bytes = value.to_le_bytes();
        let rc = RegSetValueExW(key, PCWSTR(val.as_ptr()), None, REG_DWORD, Some(&bytes));
        let _ = RegCloseKey(key);
        if rc.0 == 0 { Ok(()) } else { Err(rc.0) }
    }
}

fn reg_delete_value(path: &str, name: &str) -> Result<(), u32> {
    let sub = wide(path);
    let val = wide(name);
    unsafe {
        let mut key = HKEY::default();
        let rc = RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(sub.as_ptr()), None, KEY_SET_WOW, &mut key);
        if rc.0 != 0 {
            // 2 = the key or value is already gone.
            return if rc.0 == 2 { Ok(()) } else { Err(rc.0) };
        }
        let rc = RegDeleteValueW(key, PCWSTR(val.as_ptr()));
        let _ = RegCloseKey(key);
        if rc.0 == 0 || rc.0 == 2 { Ok(()) } else { Err(rc.0) }
    }
}

fn reg_subkeys(path: &str) -> Vec<String> {
    let sub = wide(path);
    let mut out = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        let rc = RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(sub.as_ptr()), None, KEY_READ_WOW, &mut key);
        if rc.0 != 0 {
            return out;
        }
        let mut index = 0u32;
        loop {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            let rc = RegEnumKeyExW(key, index, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None);
            if rc.0 != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
            index += 1;
        }
        let _ = RegCloseKey(key);
    }
    out
}

fn reg_restore_values(values: &[RegBackupValue]) -> Result<(), u32> {
    for v in values {
        if v.existed {
            reg_write_dword(&v.path, &v.name, v.value)?;
        } else {
            reg_delete_value(&v.path, &v.name)?;
        }
    }
    Ok(())
}

fn backup_of(path: &str, name: &str) -> RegBackupValue {
    match reg_read_dword(path, name) {
        Some(value) => RegBackupValue {
            path: path.to_string(),
            name: name.to_string(),
            existed: true,
            value,
        },
        None => RegBackupValue {
            path: path.to_string(),
            name: name.to_string(),
            existed: false,
            value: 0,
        },
    }
}

fn apply_tcp_values() -> Result<Vec<RegBackupValue>, u32> {
    let base = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
    let mut backups = Vec::new();
    let mut last_err: Option<u32> = None;
    for sub in reg_subkeys(base) {
        if !sub.starts_with('{') {
            continue;
        }
        let path = format!("{base}\\{sub}");
        for name in ["TcpNoDelay", "TcpAckFrequency"] {
            let backup = backup_of(&path, name);
            match reg_write_dword(&path, name, 1) {
                Ok(()) => backups.push(backup),
                Err(code) => last_err = Some(code),
            }
        }
    }
    if backups.is_empty() {
        if let Some(code) = last_err {
            return Err(code);
        }
    }
    Ok(backups)
}

fn apply_netbios_values() -> Result<Vec<RegBackupValue>, u32> {
    let base = r"SYSTEM\CurrentControlSet\Services\NetBT\Parameters\Interfaces";
    let mut backups = Vec::new();
    let mut last_err: Option<u32> = None;
    for sub in reg_subkeys(base) {
        if !sub.starts_with("Tcpip_") {
            continue;
        }
        let path = format!("{base}\\{sub}");
        let backup = backup_of(&path, "NetbiosOptions");
        match reg_write_dword(&path, "NetbiosOptions", 2) {
            Ok(()) => backups.push(backup),
            Err(code) => last_err = Some(code),
        }
    }
    if backups.is_empty() {
        if let Some(code) = last_err {
            return Err(code);
        }
    }
    Ok(backups)
}

const LLMNR_PATH: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient";
const LLMNR_VALUE: &str = "EnableMulticast";

fn apply_llmnr_value() -> Result<RegBackupValue, u32> {
    let backup = backup_of(LLMNR_PATH, LLMNR_VALUE);
    reg_write_dword(LLMNR_PATH, LLMNR_VALUE, 0)?;
    Ok(backup)
}

// ---------- process helpers ----------

fn ntdll_call(name: PCSTR, handle: HANDLE) -> Option<i32> {
    unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let proc = GetProcAddress(ntdll, name)?;
        let f: unsafe extern "system" fn(HANDLE) -> i32 = std::mem::transmute(proc);
        Some(f(handle))
    }
}

/// Suspend or resume one process with NtSuspendProcess / NtResumeProcess.
/// Returns Ok(true) when the call ran on the expected exe, Ok(false) when the
/// process is gone or its PID now belongs to another program, Err(code) when
/// Windows refused.
fn suspend_or_resume(pid: u32, expected: &str, suspend: bool) -> Result<bool, u32> {
    if pid == 0 || pid == 4 || expected.trim().is_empty() {
        return Ok(false);
    }
    if is_anticheat_process(expected) {
        return Ok(false);
    }
    if suspend && helper_app_for_exe(expected).is_none() {
        return Ok(false);
    }
    unsafe {
        let access = PROCESS_ACCESS_RIGHTS(PROCESS_SUSPEND_RESUME) | PROCESS_QUERY_LIMITED_INFORMATION;
        let handle = match OpenProcess(access, false, pid) {
            Ok(h) => h,
            Err(_) => {
                let code = GetLastError().0;
                if code == ERROR_ACCESS_DENIED && super::optimize::alive(pid) {
                    return Err(code);
                }
                return Ok(false);
            }
        };
        if !super::optimize::same_exe(handle, expected) {
            let _ = CloseHandle(handle);
            return Ok(false);
        }
        let status = if suspend {
            ntdll_call(s!("NtSuspendProcess"), handle)
        } else {
            ntdll_call(s!("NtResumeProcess"), handle)
        };
        let _ = CloseHandle(handle);
        match status {
            Some(0) => Ok(true),
            Some(code) => Err(code as u32),
            None => Err(2),
        }
    }
}

fn empty_working_set(pid: u32) -> bool {
    unsafe {
        let access = PROCESS_ACCESS_RIGHTS(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA);
        let Ok(handle) = OpenProcess(access, false, pid) else {
            return false;
        };
        let mut ok = false;
        if let Ok(lib) = LoadLibraryW(w!("psapi.dll")) {
            if let Some(proc) = GetProcAddress(lib, s!("EmptyWorkingSet")) {
                let f: unsafe extern "system" fn(HANDLE) -> i32 = std::mem::transmute(proc);
                ok = f(handle) != 0;
            }
        }
        let _ = CloseHandle(handle);
        ok
    }
}

// ---------- SystemBoost ----------

/// Live state of the system-level actions and the backup needed to undo them.
pub struct SystemBoost {
    pub pc_kind: String,
    /// Hex GUID of the user's plan when Noraway switched the power plan.
    pub orig_plan: Option<String>,
    /// True when the user's plan was already High performance while wanted.
    pub at_high: bool,
    pub suspended: Vec<SuspendedHelper>,
    pub tcp_changed: bool,
    pub tcp_backup: Vec<RegBackupValue>,
    pub netbios_changed: bool,
    pub netbios_backup: Vec<RegBackupValue>,
    pub llmnr_backup: Option<RegBackupValue>,
    pub dirty: bool,
    pub note: String,
    pub admin_required: bool,
}

impl SystemBoost {
    pub fn new() -> Self {
        let mut s = Self {
            pc_kind: detect_pc_kind().to_string(),
            orig_plan: None,
            at_high: false,
            suspended: Vec::new(),
            tcp_changed: false,
            tcp_backup: Vec::new(),
            netbios_changed: false,
            netbios_backup: Vec::new(),
            llmnr_backup: None,
            dirty: false,
            note: String::new(),
            admin_required: false,
        };
        // After a crash, put back what the previous run left behind.
        let backup = load_system_backup();
        if !backup.is_empty() {
            s.restore_backup(backup);
            s.dirty = true;
            s.save_if_dirty();
        }
        s
    }

    fn restore_backup(&mut self, backup: OptimizerSystemBackup) {
        let mut failed = false;
        let mut admin = false;
        for h in backup.suspended_helpers {
            match suspend_or_resume(h.pid, &h.name, false) {
                Ok(_) => {}
                Err(code) => {
                    if code == ERROR_ACCESS_DENIED {
                        admin = true;
                    }
                    self.suspended.push(h);
                    failed = true;
                }
            }
        }
        if backup.power_plan_changed && restore_power_plan_hex(&backup.original_power_plan).is_err() {
            self.orig_plan = Some(backup.original_power_plan.clone());
            failed = true;
            admin = true;
        }
        if backup.tcp_changed {
            if reg_restore_values(&backup.tcp_backup).is_err() {
                self.tcp_changed = true;
                self.tcp_backup = backup.tcp_backup.clone();
                failed = true;
                admin = true;
            }
        }
        if backup.netbios_changed {
            if reg_restore_values(&backup.netbios_backup).is_err() {
                self.netbios_changed = true;
                self.netbios_backup = backup.netbios_backup.clone();
                failed = true;
                admin = true;
            }
        }
        if let Some(lb) = backup.llmnr_backup.clone() {
            if reg_restore_values(std::slice::from_ref(&lb)).is_err() {
                self.llmnr_backup = Some(lb);
                failed = true;
                admin = true;
            }
        }
        if failed {
            self.note = "Noraway could not put back every Windows change from the last run. It will try again. Start Noraway as administrator if Windows refused.".to_string();
            self.admin_required = admin;
        }
    }

    pub fn backup(&self) -> OptimizerSystemBackup {
        OptimizerSystemBackup {
            power_plan_changed: self.orig_plan.is_some(),
            original_power_plan: self.orig_plan.clone().unwrap_or_default(),
            suspended_helpers: self.suspended.clone(),
            tcp_changed: self.tcp_changed,
            tcp_backup: self.tcp_backup.clone(),
            netbios_changed: self.netbios_changed,
            netbios_backup: self.netbios_backup.clone(),
            llmnr_backup: self.llmnr_backup.clone(),
        }
    }

    pub fn save_if_dirty(&mut self) {
        if self.dirty {
            let backup = self.backup();
            let _ = save_system_backup(&backup);
            self.dirty = false;
        }
    }

    /// Put every system change back now. Anything Windows refuses stays in the
    /// backup and is tried again on the next call or the next start.
    pub fn restore_all(&mut self) {
        let mut failed = false;
        let mut admin = false;
        let pending = std::mem::take(&mut self.suspended);
        for h in pending {
            match suspend_or_resume(h.pid, &h.name, false) {
                Ok(_) => self.dirty = true,
                Err(code) => {
                    if code == ERROR_ACCESS_DENIED {
                        admin = true;
                    }
                    self.suspended.push(h);
                    failed = true;
                }
            }
        }
        if let Some(hex) = self.orig_plan.clone() {
            match restore_power_plan_hex(&hex) {
                Ok(()) => {
                    self.orig_plan = None;
                    self.dirty = true;
                }
                Err(_) => {
                    failed = true;
                    admin = true;
                }
            }
        }
        self.at_high = false;
        if self.tcp_changed {
            match reg_restore_values(&self.tcp_backup) {
                Ok(()) => {
                    self.tcp_changed = false;
                    self.tcp_backup.clear();
                    self.dirty = true;
                }
                Err(_) => {
                    failed = true;
                    admin = true;
                }
            }
        }
        if self.netbios_changed {
            match reg_restore_values(&self.netbios_backup) {
                Ok(()) => {
                    self.netbios_changed = false;
                    self.netbios_backup.clear();
                    self.dirty = true;
                }
                Err(_) => {
                    failed = true;
                    admin = true;
                }
            }
        }
        if let Some(lb) = self.llmnr_backup.clone() {
            match reg_restore_values(std::slice::from_ref(&lb)) {
                Ok(()) => {
                    self.llmnr_backup = None;
                    self.dirty = true;
                }
                Err(_) => {
                    failed = true;
                    admin = true;
                }
            }
        }
        self.note = if failed {
            "Windows refused to put some changes back. Start Noraway as administrator and press Restore everything again.".to_string()
        } else {
            String::new()
        };
        self.admin_required = failed && admin;
        self.dirty = true;
    }

    /// One watcher pass: keep helper apps, power plan and network values in
    /// line with what the active games ask for.
    pub fn apply(&mut self, desired: &SystemDesired, list: &[ProcessEntry], own_pid: u32) {
        let wanted: Vec<String> = desired.helper_exes.iter().map(|e| e.to_ascii_lowercase()).collect();
        let mut failed = false;
        let mut admin = false;

        // Resume helper processes that are no longer wanted or already gone.
        let current = std::mem::take(&mut self.suspended);
        for h in current {
            let lower = h.name.to_ascii_lowercase();
            let wanted_now = wanted.iter().any(|e| *e == lower);
            let alive_now = list.iter().any(|p| p.pid == h.pid && p.name.eq_ignore_ascii_case(&h.name));
            if wanted_now && alive_now {
                self.suspended.push(h);
                continue;
            }
            match suspend_or_resume(h.pid, &h.name, false) {
                Ok(_) => self.dirty = true,
                Err(code) => {
                    if code == ERROR_ACCESS_DENIED {
                        admin = true;
                    }
                    self.suspended.push(h);
                    failed = true;
                }
            }
        }

        // Suspend new helper processes that are on the user's ticked list.
        for p in list {
            if p.pid == 0 || p.pid == 4 || p.pid == own_pid || self.suspended.iter().any(|h| h.pid == p.pid) {
                continue;
            }
            let lower = p.name.to_ascii_lowercase();
            if !wanted.iter().any(|e| *e == lower) {
                continue;
            }
            if is_anticheat_process(&p.name) || helper_app_for_exe(&p.name).is_none() {
                continue;
            }
            match suspend_or_resume(p.pid, &p.name, true) {
                Ok(true) => {
                    self.suspended.push(SuspendedHelper { pid: p.pid, name: p.name.clone() });
                    self.dirty = true;
                }
                Ok(false) => {}
                Err(code) => {
                    if code == ERROR_ACCESS_DENIED {
                        admin = true;
                    }
                    failed = true;
                }
            }
        }

        // Power plan: switch to High performance while wanted, put the old plan back.
        if desired.power_plan {
            if self.orig_plan.is_none() {
                match active_power_plan() {
                    Some(cur) if normalize_plan_guid(&cur) == POWER_PLAN_HIGH_PERFORMANCE => {
                        self.at_high = true;
                    }
                    Some(cur) => match set_power_plan(POWER_PLAN_HIGH_PERFORMANCE) {
                        Ok(()) => {
                            self.orig_plan = Some(cur);
                            self.at_high = true;
                            self.dirty = true;
                        }
                        Err(_) => {
                            failed = true;
                            admin = true;
                        }
                    },
                    None => {
                        self.at_high = false;
                    }
                }
            } else {
                self.at_high = true;
            }
        } else {
            self.at_high = false;
            if let Some(hex) = self.orig_plan.clone() {
                match restore_power_plan_hex(&hex) {
                    Ok(()) => {
                        self.orig_plan = None;
                        self.dirty = true;
                    }
                    Err(_) => {
                        failed = true;
                        admin = true;
                    }
                }
            }
        }

        // Network tweaks, each with its own backup and restore.
        if desired.net_tcp && !self.tcp_changed {
            match apply_tcp_values() {
                Ok(backups) if !backups.is_empty() => {
                    self.tcp_changed = true;
                    self.tcp_backup = backups;
                    self.dirty = true;
                }
                Ok(_) => {}
                Err(code) => {
                    if code == ERROR_ACCESS_DENIED || code == 5 {
                        admin = true;
                    }
                    failed = true;
                }
            }
        } else if !desired.net_tcp && self.tcp_changed {
            match reg_restore_values(&self.tcp_backup) {
                Ok(()) => {
                    self.tcp_changed = false;
                    self.tcp_backup.clear();
                    self.dirty = true;
                }
                Err(_) => {
                    failed = true;
                    admin = true;
                }
            }
        }

        if desired.net_netbios && !self.netbios_changed {
            match apply_netbios_values() {
                Ok(backups) if !backups.is_empty() => {
                    self.netbios_changed = true;
                    self.netbios_backup = backups;
                    self.dirty = true;
                }
                Ok(_) => {}
                Err(_) => {
                    failed = true;
                    admin = true;
                }
            }
        } else if !desired.net_netbios && self.netbios_changed {
            match reg_restore_values(&self.netbios_backup) {
                Ok(()) => {
                    self.netbios_changed = false;
                    self.netbios_backup.clear();
                    self.dirty = true;
                }
                Err(_) => {
                    failed = true;
                    admin = true;
                }
            }
        }

        if desired.net_llmnr && self.llmnr_backup.is_none() {
            match apply_llmnr_value() {
                Ok(backup) => {
                    self.llmnr_backup = Some(backup);
                    self.dirty = true;
                }
                Err(_) => {
                    failed = true;
                    admin = true;
                }
            }
        } else if !desired.net_llmnr && self.llmnr_backup.is_some() {
            if let Some(lb) = self.llmnr_backup.clone() {
                match reg_restore_values(std::slice::from_ref(&lb)) {
                    Ok(()) => {
                        self.llmnr_backup = None;
                        self.dirty = true;
                    }
                    Err(_) => {
                        failed = true;
                        admin = true;
                    }
                }
            }
        }

        if failed {
            self.note = "Windows refused part of the system optimizer (helper suspend, power plan or network change). Start Noraway as administrator with the normal Windows prompt, or turn that switch off.".to_string();
            self.admin_required = admin;
        } else {
            self.note.clear();
            self.admin_required = false;
        }
    }

    /// EmptyWorkingSet on a safe set of processes: no system process, no
    /// anti-cheat, no helper app, not Noraway and not the game itself.
    pub fn trim_memory(&mut self, list: &[ProcessEntry], own_pid: u32, game_pids: &[u32]) -> u32 {
        let suspended: Vec<u32> = self.suspended.iter().map(|h| h.pid).collect();
        let pids = trim_pids(list, own_pid, game_pids, &suspended);
        let mut count = 0u32;
        for pid in pids {
            if empty_working_set(pid) {
                count += 1;
            }
        }
        count
    }
}
