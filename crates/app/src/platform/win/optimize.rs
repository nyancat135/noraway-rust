//! Game optimizer for every game in the built-in catalog and every game found
//! in the Steam and Epic libraries (read-only scan, see `installed.rs`).
//!
//! It finds the game process by exe name (and folder for shared exe names such
//! as javaw.exe, or for detected games that are not in the catalog), raises
//! its priority class, its Normal threads, and (optionally) its I/O and memory
//! priority while the game runs, and lowers Noraway itself. The optional
//! system actions (helper app suspend, memory trim, power plan, network
//! tweaks) live in `system_boost`. Everything is put back when the game closes,
//! the switch goes off, Noraway quits, the user presses Restore everything, or
//! on the next start after a crash.
//!
//! No game file is written, no game config or registry key is changed, no
//! anti-cheat process is ever touched, and the game process is never injected,
//! hooked or opened for memory access.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use noraway_core::games::{GameRule, ManualGame, build_library, match_rule_process};
use noraway_core::optimizer::{
    ERROR_INVALID_PARAMETER, HELPER_APPS, IO_PRIORITY_HIGH, MEMORY_PRIORITY_HIGH, OptimizerStatusInput,
    POWER_PLAN_HIGH_PERFORMANCE, PRIORITY_CLASS_REALTIME, ProcessEntry, build_optimizer_status,
    describe_optimizer_error, helper_selected, needs_admin, normalize_plan_guid, power_plan_name,
    priority_class_name, priority_rank, target_priority_class,
};
use noraway_core::types::*;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD,
    THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, GetPriorityClass, GetThreadPriority, OpenProcess, OpenThread,
    QueryFullProcessImageNameW, SetPriorityClass, SetThreadPriority, BELOW_NORMAL_PRIORITY_CLASS,
    IDLE_PRIORITY_CLASS, PROCESS_CREATION_FLAGS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    THREAD_PRIORITY, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL, THREAD_QUERY_LIMITED_INFORMATION,
    THREAD_SET_INFORMATION,
};
use windows::core::{PWSTR, s, w};

use crate::runtime::Shared;
use super::installed;
use super::system_boost::{SystemBoost, SystemDesired, restore_power_plan_hex};

pub use super::system_boost::active_power_plan;

const MAX_THREADS: usize = 16;
const PROCESS_IO_PRIORITY_CLASS: u32 = 33;
const STILL_ACTIVE: u32 = 259;

// ---------- run-time loaded Win32 calls ----------

type FnNtQuery = unsafe extern "system" fn(isize, u32, *mut c_void, u32, *mut u32) -> i32;
type FnNtSet = unsafe extern "system" fn(isize, u32, *mut c_void, u32) -> i32;
type FnMem = unsafe extern "system" fn(isize, i32, *mut c_void, u32) -> i32;

struct Api {
    nt_query_info: FnNtQuery,
    nt_set_info: FnNtSet,
    mem_get: Option<FnMem>,
    mem_set: Option<FnMem>,
}

unsafe fn proc_of(module: isize, name: windows::core::PCSTR) -> Option<usize> {
    unsafe {
        let h = windows::Win32::Foundation::HMODULE(module as *mut c_void);
        GetProcAddress(h, name).map(|p| p as usize)
    }
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let kernel32 = GetModuleHandleW(w!("kernel32.dll")).ok()?;
        let nt = ntdll.0 as isize;
        let k32 = kernel32.0 as isize;
        let nt_query_info: FnNtQuery = std::mem::transmute(proc_of(nt, s!("NtQueryInformationProcess"))?);
        let nt_set_info: FnNtSet = std::mem::transmute(proc_of(nt, s!("NtSetInformationProcess"))?);
        let mem_get = proc_of(k32, s!("GetProcessInformation")).map(|p| std::mem::transmute::<usize, FnMem>(p));
        let mem_set = proc_of(k32, s!("SetProcessInformation")).map(|p| std::mem::transmute::<usize, FnMem>(p));
        Some(Api { nt_query_info, nt_set_info, mem_get, mem_set })
    })
    .as_ref()
}

fn raw(h: HANDLE) -> isize {
    h.0 as isize
}

fn mem_get(h: HANDLE, out: &mut u32) -> bool {
    let Some(a) = api() else { return false };
    let Some(f) = a.mem_get else { return false };
    let mut info = *out;
    let ok = unsafe { f(raw(h), 0, &mut info as *mut u32 as *mut c_void, 4) } != 0;
    if ok {
        *out = info;
    }
    ok
}

fn mem_set(h: HANDLE, value: u32) -> bool {
    let Some(a) = api() else { return false };
    let Some(f) = a.mem_set else { return false };
    let mut info = value;
    unsafe { f(raw(h), 0, &mut info as *mut u32 as *mut c_void, 4) != 0 }
}

// ---------- process helpers ----------

fn list_processes() -> Vec<ProcessEntry> {
    let mut list = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return list;
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let n = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                let name = String::from_utf16_lossy(&pe.szExeFile[..n]);
                if !name.is_empty() {
                    list.push(ProcessEntry { pid: pe.th32ProcessID, name, path: None });
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    list
}

/// Full exe path of a process (read-only query; no game memory is opened).
fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, Default::default(), PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if ok && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

pub(super) fn alive(pid: u32) -> bool {
    unsafe {
        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => {
                let mut code = 0u32;
                let alive = if GetExitCodeProcess(h, &mut code).is_ok() {
                    code == STILL_ACTIVE
                } else {
                    true
                };
                let _ = CloseHandle(h);
                alive
            }
            // Access denied still means the process exists.
            Err(_) => GetLastError().0 == noraway_core::optimizer::ERROR_ACCESS_DENIED,
        }
    }
}

/// Does the process with this pid still run the exe with this name? Stops PID reuse from hurting another program.
pub(super) fn same_exe(h: HANDLE, name: &str) -> bool {
    unsafe {
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        if QueryFullProcessImageNameW(h, Default::default(), PWSTR(buf.as_mut_ptr()), &mut len).is_err() {
            return false;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let base = full.rsplit('\\').next().unwrap_or(&full);
        base.eq_ignore_ascii_case(name)
    }
}

fn open_game(pid: u32) -> Option<HANDLE> {
    unsafe { OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok() }
}

/// Common Windows processes skipped when a rule has to read paths for every
/// process (only when a detected game has no exe name at all).
fn is_system_exe(name: &str) -> bool {
    const SYSTEM: [&str; 34] = [
        "system",
        "registry",
        "memory compression",
        "secure system",
        "smss.exe",
        "csrss.exe",
        "wininit.exe",
        "services.exe",
        "lsass.exe",
        "winlogon.exe",
        "svchost.exe",
        "dwm.exe",
        "explorer.exe",
        "sihost.exe",
        "taskhostw.exe",
        "fontdrvhost.exe",
        "runtimebroker.exe",
        "searchhost.exe",
        "searchapp.exe",
        "startmenuexperiencehost.exe",
        "shellexperiencehost.exe",
        "textinputhost.exe",
        "applicationframehost.exe",
        "lockapp.exe",
        "systemsettings.exe",
        "conhost.exe",
        "dllhost.exe",
        "spoolsv.exe",
        "ctfmon.exe",
        "audiodg.exe",
        "widgets.exe",
        "widgetservice.exe",
        "backgroundtaskhost.exe",
        "phoneexperiencehost.exe",
    ];
    SYSTEM.contains(&name)
}

// ---------- state ----------

#[derive(Clone)]
struct OptState {
    key: String,
    name: String,
    processes: Vec<String>,
    path_hints: Vec<String>,
    settings: GameOptimizerSettings,
    enabled: bool,
    target_class: u32,
    want_io: bool,
    want_mem: bool,
    want_own: bool,
    app_pid: u32,
    // values of the active boost, kept so they can be put back
    active: bool,
    pid: u32,
    exe_name: String,
    now_class: u32,
    orig_class: u32,
    class_changed: bool,
    boosted: bool,
    tids: Vec<(u32, i32)>,
    thread_changed: bool,
    io_changed: bool,
    orig_io: i64,
    io_now: i64,
    mem_changed: bool,
    orig_mem: i64,
    mem_now: i64,
    lowered_own: bool,
    prev_helper_class: u32,
    prev_app_class: u32,
    trim_done: bool,
    trimmed_count: u32,
    // what was last reported
    last_state: u8, // 0 none, 1 watching, 2 active, 3 fail
    fail_pid: u32,
    fail_code: u32,
    fail_tick: u64,
    note: Option<String>,
}

impl OptState {
    fn new(rule: &GameRule) -> Self {
        // A new game starts with the default settings: optimized while it runs.
        let settings = GameOptimizerSettings::default();
        Self {
            key: rule.key.clone(),
            name: rule.name.clone(),
            processes: rule.processes.clone(),
            path_hints: rule.path_hints.clone(),
            enabled: settings.enabled,
            target_class: target_priority_class(settings.priority),
            want_io: settings.io_memory,
            want_mem: settings.io_memory,
            want_own: settings.lower_noraway,
            settings,
            app_pid: std::process::id(),
            active: false,
            pid: 0,
            exe_name: String::new(),
            now_class: 0,
            orig_class: 0,
            class_changed: false,
            boosted: false,
            tids: Vec::new(),
            thread_changed: false,
            io_changed: false,
            orig_io: -1,
            io_now: -1,
            mem_changed: false,
            orig_mem: -1,
            mem_now: -1,
            lowered_own: false,
            prev_helper_class: 0,
            prev_app_class: 0,
            trim_done: false,
            trimmed_count: 0,
            last_state: 0,
            fail_pid: 0,
            fail_code: 0,
            fail_tick: 0,
            note: None,
        }
    }

    fn clear_record(&mut self) {
        self.active = false;
        self.pid = 0;
        self.exe_name.clear();
        self.orig_class = 0;
        self.class_changed = false;
        self.boosted = false;
        self.tids.clear();
        self.thread_changed = false;
        self.io_changed = false;
        self.io_now = -1;
        self.orig_io = -1;
        self.mem_changed = false;
        self.mem_now = -1;
        self.orig_mem = -1;
        self.trim_done = false;
        self.trimmed_count = 0;
    }

    fn pending(&self) -> Option<OptimizerPendingRestore> {
        // The power plan and network values are saved in the system backup file
        // now; the per-game record keeps the game process values from old files.
        let any = self.class_changed || self.io_changed || self.mem_changed;
        if !any {
            return None;
        }
        Some(OptimizerPendingRestore {
            game: Some(self.key.clone()),
            pid: self.pid,
            name: self.exe_name.clone(),
            original_class: self.orig_class,
            class_changed: self.class_changed,
            io_changed: self.io_changed,
            original_io: self.orig_io,
            memory_changed: self.mem_changed,
            original_memory: self.orig_mem,
            power_plan_changed: false,
            original_power_plan: String::new(),
        })
    }
}

struct OptThread {
    states: Vec<OptState>,
    /// Games added by hand on the Optimizer screen, kept across rescans.
    manual: Vec<ManualGame>,
    shared: Arc<Mutex<Shared>>,
    /// Counts watcher ticks; used to scan processes slower when no optimizer is on.
    tick_count: u64,
    /// pid -> (exe name, full path) for rules that need the process path.
    path_cache: HashMap<u32, (String, Option<String>)>,
    /// Last running game keys written to `Shared`, to avoid needless locks.
    last_running: Vec<String>,
    /// System-level changes (helpers, memory trim, power plan, network) and their backup.
    sys: SystemBoost,
    /// After Restore everything: no new changes until the game closes or a switch changes.
    paused: bool,
    /// Helper app ids that run right now (for the tick list on screen).
    helper_running: Vec<String>,
    pid_own: u32,
}

enum OptCmd {
    Set(String, GameOptimizerSettings),
    Restore(OptimizerPendingRestore),
    Scan,
    SetManual(Vec<ManualGame>),
    RestoreAll,
    Shutdown,
}

pub struct OptimizerHandle {
    tx: Sender<OptCmd>,
}

impl OptimizerHandle {
    pub fn set(&self, game: &str, settings: GameOptimizerSettings) {
        let _ = self.tx.send(OptCmd::Set(game.to_string(), settings));
    }

    pub fn restore_pending(&self, record: OptimizerPendingRestore) {
        let _ = self.tx.send(OptCmd::Restore(record));
    }

    pub fn scan(&self) {
        let _ = self.tx.send(OptCmd::Scan);
    }

    pub fn set_manual(&self, games: Vec<ManualGame>) {
        let _ = self.tx.send(OptCmd::SetManual(games));
    }

    pub fn restore_everything(&self) {
        let _ = self.tx.send(OptCmd::RestoreAll);
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(OptCmd::Shutdown);
    }
}

pub fn spawn(shared: Arc<Mutex<Shared>>) -> OptimizerHandle {
    let (tx, rx) = channel::<OptCmd>();
    let _ = thread::Builder::new()
        .name("noraway-optimizer".to_string())
        .spawn(move || run(shared, rx));
    OptimizerHandle { tx }
}

fn run(shared: Arc<Mutex<Shared>>, rx: Receiver<OptCmd>) {
    let mut th = OptThread {
        states: Vec::new(),
        manual: Vec::new(),
        shared,
        tick_count: 0,
        path_cache: HashMap::new(),
        last_running: Vec::new(),
        sys: SystemBoost::new(),
        paused: false,
        helper_running: Vec::new(),
        pid_own: std::process::id(),
    };
    // Read the installed games once, then watch them.
    th.rescan(true);
    th.publish_system();
    th.sys.save_if_dirty();
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(cmd) => {
                let mut quit = th.handle(cmd);
                while let Ok(cmd) = rx.try_recv() {
                    if th.handle(cmd) {
                        quit = true;
                    }
                }
                if quit {
                    break;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => th.tick(),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                th.shutdown();
                break;
            }
        }
    }
}

impl OptThread {
    /// Returns true when the thread must stop.
    fn handle(&mut self, cmd: OptCmd) -> bool {
        match cmd {
            OptCmd::Set(game, settings) => {
                self.cmd_set(&game, settings);
                false
            }
            OptCmd::Restore(record) => {
                self.restore_pending(record);
                false
            }
            OptCmd::Scan => {
                self.rescan(false);
                false
            }
            OptCmd::SetManual(games) => {
                self.manual = games;
                self.rescan(false);
                false
            }
            OptCmd::RestoreAll => {
                self.restore_everything_now();
                false
            }
            OptCmd::Shutdown => {
                self.shutdown();
                true
            }
        }
    }

    /// Scan installed games again and bring the watcher list in line.
    fn rescan(&mut self, initial: bool) {
        let installed = installed::scan();
        let (infos, rules) = build_library(&installed, &self.manual);
        if let Ok(mut sh) = self.shared.lock() {
            if sh.games != infos {
                sh.games = infos;
            }
        }
        // Keep states for keys that still exist, add new games, drop the rest.
        let mut old = std::mem::take(&mut self.states);
        let mut kept: Vec<OptState> = Vec::with_capacity(rules.len());
        let mut removed: Vec<OptState> = Vec::new();
        for rule in &rules {
            let found = old.iter().position(|s| s.key == rule.key);
            match found {
                Some(pos) => {
                    let mut state = old.remove(pos);
                    state.name = rule.name.clone();
                    state.processes = rule.processes.clone();
                    state.path_hints = rule.path_hints.clone();
                    kept.push(state);
                }
                None => kept.push(OptState::new(rule)),
            }
        }
        removed.append(&mut old);
        self.states = kept;
        for gone in removed {
            if gone.active {
                // Put the values back for a game that is no longer in the list.
                self.states.push(gone);
                let idx = self.states.len() - 1;
                self.restore_game(idx);
                self.states.pop();
            }
        }
        let live: HashSet<String> = self.states.iter().map(|s| s.key.clone()).collect();
        if let Ok(mut sh) = self.shared.lock() {
            sh.optimizer.retain(|k, _| live.contains(k));
            sh.pending.retain(|k, _| live.contains(k));
        }
        for i in 0..self.states.len() {
            self.publish(i);
        }
        if !initial {
            self.tick();
        }
    }

    fn publish(&self, game: usize) {
        let s = &self.states[game];
        let phase = if !s.enabled {
            OptimizerPhase::Off
        } else if s.active {
            OptimizerPhase::Active
        } else if s.last_state == 3 {
            OptimizerPhase::Error
        } else {
            OptimizerPhase::Watching
        };
        let sys = &self.sys;
        let power_active = sys.orig_plan.is_some() || sys.at_high;
        let game_info = if s.active {
            Some(OptimizerGame {
                pid: s.pid,
                name: s.exe_name.clone(),
                priority_class: s.now_class,
                priority: priority_class_name(s.now_class),
                original_priority: priority_class_name(s.orig_class),
                boosted: s.boosted,
                thread_changed: s.thread_changed,
                io_now: if s.io_now >= 0 { Some(s.io_now) } else { None },
                io_changed: s.io_changed,
                memory_now: if s.mem_now >= 0 { Some(s.mem_now) } else { None },
                memory_changed: s.mem_changed,
                lowered_own: s.lowered_own,
                plan_changed: s.settings.power_plan && power_active,
                original_plan: sys.orig_plan.clone(),
                helpers_suspended: if s.settings.suspend_helpers { sys.suspended.len() as u32 } else { 0 },
                memory_trimmed: if s.settings.trim_memory { s.trimmed_count } else { 0 },
                net_tcp: s.settings.net_tcp_nodelay && sys.tcp_changed,
                net_netbios: s.settings.net_disable_netbios && sys.netbios_changed,
                net_llmnr: s.settings.net_disable_llmnr && sys.llmnr_backup.is_some(),
            })
        } else {
            None
        };
        let error_code = if phase == OptimizerPhase::Error { Some(s.fail_code) } else { None };
        // Administrator rights can only be requested when Noraway does not have
        // them. When it is already elevated, an access-denied answer is the
        // real limit (a protected game process), not a missing right.
        let elevated = super::elevate::is_elevated();
        let admin_required = !elevated && needs_admin(error_code);
        let note = if let Some(n) = &s.note {
            Some(n.clone())
        } else if phase == OptimizerPhase::Error {
            let what = if s.active { String::new() } else { format!("{} (PID {})", s.name, s.fail_pid) };
            if elevated && error_code == Some(noraway_core::optimizer::ERROR_ACCESS_DENIED) {
                Some(format!(
                    "{what}: Windows refused the change (access denied) even though Noraway is running as administrator. The game process is probably protected by its anti-cheat or runs as another user, so Windows does not let Noraway change its priority. Noraway keeps watching."
                ))
            } else {
                Some(format!(
                    "{what}: {}. Noraway keeps watching and tries again every 5 seconds.",
                    describe_optimizer_error(Some(s.fail_code))
                ))
            }
        } else if !self.sys.note.is_empty() {
            Some(self.sys.note.clone())
        } else {
            None
        };
        let status = build_optimizer_status(OptimizerStatusInput {
            game_key: s.key.clone(),
            game_name: s.name.clone(),
            settings: s.settings.clone(),
            phase,
            game: game_info,
            noraway_priority: None,
            admin_required,
            error_code,
            note,
        });
        let pending = if s.active { s.pending() } else { None };
        if let Ok(mut sh) = self.shared.lock() {
            sh.optimizer.insert(s.key.clone(), status);
            match pending {
                Some(rec) => {
                    sh.pending.insert(s.key.clone(), rec);
                }
                None => {
                    sh.pending.remove(&s.key);
                }
            }
        }
    }

    fn other_lowered(&self, game: usize) -> bool {
        // Any other game (not only one other) may still need Noraway lowered.
        self.states
            .iter()
            .enumerate()
            .any(|(i, s)| i != game && s.active && s.lowered_own)
    }

    fn lower_own(&mut self, game: usize) {
        unsafe {
            let self_prev = GetPriorityClass(GetCurrentProcess());
            let mut prev_helper = 0u32;
            if self_prev != 0
                && self_prev != BELOW_NORMAL_PRIORITY_CLASS.0
                && self_prev != IDLE_PRIORITY_CLASS.0
                && SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS).is_ok()
            {
                prev_helper = self_prev;
            }
            let app_pid = self.states[game].app_pid;
            let mut prev_app = 0u32;
            if app_pid != 0 {
                if let Some(h) = open_game(app_pid) {
                    let prev = GetPriorityClass(h);
                    if prev != 0
                        && prev != BELOW_NORMAL_PRIORITY_CLASS.0
                        && prev != IDLE_PRIORITY_CLASS.0
                        && SetPriorityClass(h, BELOW_NORMAL_PRIORITY_CLASS).is_ok()
                    {
                        prev_app = prev;
                    }
                    let _ = CloseHandle(h);
                }
            }
            let s = &mut self.states[game];
            s.prev_helper_class = prev_helper;
            s.prev_app_class = prev_app;
            s.lowered_own = prev_helper != 0 || prev_app != 0;
        }
    }

    fn restore_own(&mut self, game: usize) {
        if self.other_lowered(game) {
            let s = &mut self.states[game];
            s.prev_helper_class = 0;
            s.prev_app_class = 0;
            s.lowered_own = false;
            return;
        }
        unsafe {
            let (prev_helper, prev_app, app_pid) = {
                let s = &self.states[game];
                (s.prev_helper_class, s.prev_app_class, s.app_pid)
            };
            if prev_helper != 0 {
                let _ = SetPriorityClass(GetCurrentProcess(), PROCESS_CREATION_FLAGS(prev_helper));
            }
            if prev_app != 0 {
                if let Some(h) = open_game(app_pid) {
                    let _ = SetPriorityClass(h, PROCESS_CREATION_FLAGS(prev_app));
                    let _ = CloseHandle(h);
                }
            }
        }
        let s = &mut self.states[game];
        s.prev_helper_class = 0;
        s.prev_app_class = 0;
        s.lowered_own = false;
    }

    fn boost(&mut self, game: usize, pid: u32, name: String) {
        let target = self.states[game].target_class;
        let Some(h) = open_game(pid) else {
            let code = unsafe { GetLastError().0 };
            self.fail(game, pid, name, code);
            return;
        };
        unsafe {
            let prev = GetPriorityClass(h);
            if prev == 0 {
                let code = GetLastError().0;
                let _ = CloseHandle(h);
                self.fail(game, pid, name, code);
                return;
            }
            let (want_io, want_mem, want_own, app_pid) = {
                let s = &mut self.states[game];
                s.clear_record();
                s.orig_class = prev;
                (s.want_io, s.want_mem, s.want_own, s.app_pid)
            };
            let prev_rank = priority_rank(prev);
            let prev_already = prev_rank > priority_rank(target) || prev_rank == priority_rank(target);
            if !prev_already {
                if SetPriorityClass(h, PROCESS_CREATION_FLAGS(target)).is_err() {
                    let code = GetLastError().0;
                    let _ = CloseHandle(h);
                    self.fail(game, pid, name, code);
                    return;
                }
                self.states[game].class_changed = true;
            }

            // Main threads: only the threads that run at Normal today go to Above normal.
            if let Ok(ts) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) {
                let mut te = THREADENTRY32 {
                    dwSize: size_of::<THREADENTRY32>() as u32,
                    ..Default::default()
                };
                if Thread32First(ts, &mut te).is_ok() {
                    loop {
                        if te.th32OwnerProcessID == pid && self.states[game].tids.len() < MAX_THREADS {
                            if let Ok(th) = OpenThread(
                                THREAD_SET_INFORMATION | THREAD_QUERY_LIMITED_INFORMATION,
                                false,
                                te.th32ThreadID,
                            ) {
                                let tp = GetThreadPriority(th);
                                if tp == THREAD_PRIORITY_NORMAL.0
                                    && SetThreadPriority(th, THREAD_PRIORITY_ABOVE_NORMAL).is_ok()
                                {
                                    let s = &mut self.states[game];
                                    s.tids.push((te.th32ThreadID, tp));
                                    s.thread_changed = true;
                                }
                                let _ = CloseHandle(th);
                            }
                        }
                        if Thread32Next(ts, &mut te).is_err() {
                            break;
                        }
                    }
                }
                let _ = CloseHandle(ts);
            }

            // I/O priority (NtSetInformationProcess, ProcessIoPriority). Best effort.
            if want_io {
                if let Some(a) = api() {
                    let mut prev_io = 0u32;
                    let q = (a.nt_query_info)(raw(h), PROCESS_IO_PRIORITY_CLASS, &mut prev_io as *mut u32 as *mut c_void, 4, std::ptr::null_mut());
                    if q >= 0 {
                        let s = &mut self.states[game];
                        s.orig_io = prev_io as i64;
                        s.io_now = prev_io as i64;
                        if prev_io < IO_PRIORITY_HIGH {
                            let mut hi = IO_PRIORITY_HIGH;
                            if (a.nt_set_info)(raw(h), PROCESS_IO_PRIORITY_CLASS, &mut hi as *mut u32 as *mut c_void, 4) >= 0 {
                                let s = &mut self.states[game];
                                s.io_changed = true;
                                s.io_now = hi as i64;
                            }
                        }
                    }
                }
            }

            // Memory priority (ProcessMemoryPriority). Best effort.
            if want_mem {
                let mut prev_mem = 0u32;
                if mem_get(h, &mut prev_mem) {
                    let s = &mut self.states[game];
                    s.orig_mem = prev_mem as i64;
                    s.mem_now = prev_mem as i64;
                    if prev_mem < MEMORY_PRIORITY_HIGH && mem_set(h, MEMORY_PRIORITY_HIGH) {
                        let s = &mut self.states[game];
                        s.mem_changed = true;
                        s.mem_now = MEMORY_PRIORITY_HIGH as i64;
                    }
                }
            }

            let now_cls = GetPriorityClass(h);
            let _ = CloseHandle(h);

            let s = &mut self.states[game];
            s.active = true;
            s.pid = pid;
            s.exe_name = name;
            s.now_class = now_cls;
            s.boosted = priority_rank(now_cls) >= priority_rank(target) || now_cls == PRIORITY_CLASS_REALTIME;
            s.lowered_own = false;
            s.last_state = 2;
            s.note = None;
            s.app_pid = app_pid;
            // Lower Noraway itself after the game is set up.
            if want_own {
                self.lower_own(game);
            }
        }
        self.publish(game);
    }

    fn fail(&mut self, game: usize, pid: u32, name: String, code: u32) {
        let s = &mut self.states[game];
        s.last_state = 3;
        s.fail_pid = pid;
        s.fail_code = code;
        s.fail_tick = unsafe { GetTickCount64() };
        s.note = None;
        if s.exe_name.is_empty() {
            s.exe_name = name;
        }
        self.publish(game);
    }

    fn restore_game(&mut self, game: usize) {
        if !self.states[game].active {
            return;
        }
        let (pid, name, tids, io_changed, orig_io, mem_changed, orig_mem, class_changed, orig_class) = {
            let s = &self.states[game];
            (
                s.pid,
                s.exe_name.clone(),
                s.tids.clone(),
                s.io_changed,
                s.orig_io,
                s.mem_changed,
                s.orig_mem,
                s.class_changed,
                s.orig_class,
            )
        };
        let mut restore_failed = false;
        let mut restore_err = 0u32;

        unsafe {
            for (tid, prev) in &tids {
                if let Ok(th) = OpenThread(THREAD_SET_INFORMATION, false, *tid) {
                    let _ = SetThreadPriority(th, THREAD_PRIORITY(*prev));
                    let _ = CloseHandle(th);
                }
            }
            {
                let s = &mut self.states[game];
                s.tids.clear();
                s.thread_changed = false;
            }
            if pid != 0 {
                if let Some(h) = open_game(pid) {
                    if same_exe(h, &name) {
                        if io_changed {
                            if let Some(a) = api() {
                                let mut io = orig_io as u32;
                                (a.nt_set_info)(raw(h), PROCESS_IO_PRIORITY_CLASS, &mut io as *mut u32 as *mut c_void, 4);
                            }
                        }
                        if mem_changed {
                            mem_set(h, orig_mem as u32);
                        }
                        if class_changed && SetPriorityClass(h, PROCESS_CREATION_FLAGS(orig_class)).is_err() {
                            restore_failed = true;
                            restore_err = GetLastError().0;
                        }
                    }
                    let _ = CloseHandle(h);
                }
            }
        }

        self.restore_own(game);
        self.states[game].clear_record();
        if restore_failed {
            let label = self.states[game].name.clone();
            self.states[game].note = Some(format!(
                "Windows could not put the {label} priority back (PID {pid}, error {restore_err})."
            ));
        }
    }

    fn tick_state(&mut self, game: usize, list: &[ProcessEntry]) {
        if self.paused || !self.states[game].enabled {
            return;
        }
        if self.states[game].active {
            if alive(self.states[game].pid) {
                return;
            }
            self.restore_game(game);
            self.states[game].last_state = 1;
            self.publish(game);
            return;
        }
        let processes = self.states[game].processes.clone();
        let hints = self.states[game].path_hints.clone();
        if let Some(hit) = match_rule_process(&processes, &hints, list) {
            let s = &self.states[game];
            if s.last_state == 3 && s.fail_pid == hit.pid {
                let now = unsafe { GetTickCount64() };
                if now.wrapping_sub(s.fail_tick) < 5000 {
                    return;
                }
            }
            self.boost(game, hit.pid, hit.name);
        } else if self.states[game].last_state != 1 {
            self.states[game].last_state = 1;
            self.publish(game);
        }
    }

    /// Fill full exe paths for the processes that need them: shared exe names
    /// (javaw.exe, hl2.exe) and folder rules. The pid -> path cache keeps this
    /// cheap: each process is queried once.
    fn fill_paths(&mut self, list: &mut [ProcessEntry]) {
        let mut path_names: HashSet<String> = HashSet::new();
        let mut match_any_path = false;
        for s in &self.states {
            if !s.path_hints.is_empty() {
                for p in &s.processes {
                    path_names.insert(p.to_lowercase());
                }
                if s.enabled && s.processes.is_empty() {
                    match_any_path = true;
                }
            }
        }
        if path_names.is_empty() && !match_any_path {
            return;
        }
        for p in list.iter_mut() {
            let lower = p.name.to_lowercase();
            let need = path_names.contains(&lower) || (match_any_path && !is_system_exe(&lower));
            if !need {
                continue;
            }
            let cached = match self.path_cache.get(&p.pid) {
                Some((name, path)) if name.eq_ignore_ascii_case(&lower) => Some(path.clone()),
                _ => None,
            };
            let path = match cached {
                Some(path) => path,
                None => {
                    let path = process_path(p.pid);
                    if self.path_cache.len() > 6000 {
                        self.path_cache.clear();
                    }
                    self.path_cache.insert(p.pid, (lower.clone(), path.clone()));
                    path
                }
            };
            p.path = path;
        }
    }

    fn desired_system(&self) -> SystemDesired {
        let mut d = SystemDesired::default();
        for s in &self.states {
            if !s.active {
                continue;
            }
            let st = &s.settings;
            if st.suspend_helpers {
                for app in HELPER_APPS.iter() {
                    if helper_selected(st, app.id) {
                        for exe in app.exes {
                            let lower = exe.to_ascii_lowercase();
                            if !d.helper_exes.iter().any(|e| *e == lower) {
                                d.helper_exes.push(lower);
                            }
                        }
                    }
                }
            }
            d.power_plan |= st.power_plan;
            d.net_tcp |= st.net_tcp_nodelay;
            d.net_netbios |= st.net_disable_netbios;
            d.net_llmnr |= st.net_disable_llmnr;
        }
        d
    }

    fn publish_system(&self) {
        let status = OptimizerSystemStatus {
            paused: self.paused,
            pc_kind: self.sys.pc_kind.clone(),
            helper_running: self.helper_running.clone(),
            suspended: self.sys.suspended.clone(),
            trimmed_count: self.states.iter().filter(|s| s.active).map(|s| s.trimmed_count).sum(),
            power_changed: self.sys.orig_plan.is_some(),
            power_now: if self.sys.orig_plan.is_some() || self.sys.at_high {
                power_plan_name(Some(POWER_PLAN_HIGH_PERFORMANCE)).to_string()
            } else {
                String::new()
            },
            power_original: self
                .sys
                .orig_plan
                .as_deref()
                .map(|p| power_plan_name(Some(p)).to_string())
                .unwrap_or_default(),
            net_tcp: self.sys.tcp_changed,
            net_netbios: self.sys.netbios_changed,
            net_llmnr: self.sys.llmnr_backup.is_some(),
            note: self.sys.note.clone(),
            admin_required: self.sys.admin_required,
        };
        if let Ok(mut sh) = self.shared.lock() {
            if sh.system != status {
                sh.system = status;
            }
        }
    }

    /// Restore everything button: put every change back now and pause the
    /// optimizer until the running game closes or the user changes a switch.
    fn restore_everything_now(&mut self) {
        for game in 0..self.states.len() {
            if self.states[game].active {
                self.restore_game(game);
                self.states[game].last_state = 1;
            }
        }
        self.sys.restore_all();
        self.sys.save_if_dirty();
        self.paused = true;
        for game in 0..self.states.len() {
            self.publish(game);
        }
        self.publish_system();
    }

    fn tick(&mut self) {
        // One process snapshot per tick for all games instead of one per game.
        // The same scan keeps `running_games` fresh for auto game profiles and
        // the session log. With no optimizer on, twice a second is enough.
        let any_enabled = self.states.iter().any(|s| s.enabled);
        self.tick_count = self.tick_count.wrapping_add(1);
        if !any_enabled && self.tick_count % 5 != 0 {
            return;
        }
        let mut list = list_processes();
        self.fill_paths(&mut list);
        if self.tick_count % 600 == 0 {
            let live: HashSet<u32> = list.iter().map(|p| p.pid).collect();
            self.path_cache.retain(|pid, _| live.contains(pid));
        }
        let mut running: Vec<String> = Vec::new();
        for s in &self.states {
            if match_rule_process(&s.processes, &s.path_hints, &list).is_some() {
                running.push(s.key.clone());
            }
        }
        if running != self.last_running {
            self.last_running = running.clone();
            if let Ok(mut sh) = self.shared.lock() {
                sh.running_games = running.clone();
            }
        }
        // Helper apps that run right now, so the user can see them in the list.
        let helper_running: Vec<String> = HELPER_APPS
            .iter()
            .filter(|a| a.exes.iter().any(|e| list.iter().any(|p| p.name.eq_ignore_ascii_case(e))))
            .map(|a| a.id.to_string())
            .collect();
        if helper_running != self.helper_running {
            self.helper_running = helper_running;
        }
        // After Restore everything the optimizer stays paused until the game closes.
        if self.paused && running.is_empty() {
            self.paused = false;
        }
        if !self.paused {
            for game in 0..self.states.len() {
                if self.states[game].enabled {
                    self.tick_state(game, &list);
                }
            }
            let desired = self.desired_system();
            self.sys.apply(&desired, &list, self.pid_own);
            // Trim unused memory once per boost, after the game became active.
            let game_pids: Vec<u32> = self.states.iter().filter(|s| s.active).map(|s| s.pid).collect();
            for game in 0..self.states.len() {
                if self.states[game].active
                    && self.states[game].settings.trim_memory
                    && !self.states[game].trim_done
                {
                    let n = self.sys.trim_memory(&list, self.pid_own, &game_pids);
                    self.states[game].trim_done = true;
                    self.states[game].trimmed_count = n;
                    self.publish(game);
                }
            }
            self.sys.save_if_dirty();
        }
        let before = self
            .shared
            .lock()
            .ok()
            .map(|s| s.system.clone())
            .unwrap_or_default();
        self.publish_system();
        let after = self
            .shared
            .lock()
            .ok()
            .map(|s| s.system.clone())
            .unwrap_or_default();
        // The screen redraws when the optimizer map changes: refresh active
        // games when a system value or note changed (helper count, power plan,
        // network switch, memory trim count, warning text).
        if before != after {
            for game in 0..self.states.len() {
                if self.states[game].active {
                    self.publish(game);
                }
            }
        }
    }

    fn cmd_set(&mut self, game: &str, settings: GameOptimizerSettings) {
        let Some(idx) = self.states.iter().position(|s| s.key == game) else {
            return;
        };
        if self.states[idx].active {
            self.restore_game(idx);
        }
        self.paused = false;
        let enabled = settings.enabled;
        {
            let s = &mut self.states[idx];
            s.enabled = enabled;
            s.target_class = target_priority_class(settings.priority);
            s.want_io = settings.io_memory;
            s.want_mem = settings.io_memory;
            s.want_own = settings.lower_noraway;
            s.app_pid = self.pid_own;
            s.settings = settings;
            s.fail_pid = 0;
            s.fail_code = 0;
            s.fail_tick = 0;
            s.last_state = 0;
            s.note = None;
        }
        let mut list = if enabled { list_processes() } else { Vec::new() };
        if enabled {
            self.fill_paths(&mut list);
        }
        self.tick_state(idx, &list);
        let desired = self.desired_system();
        self.sys.apply(&desired, &list, self.pid_own);
        if self.states[idx].active && self.states[idx].settings.trim_memory && !self.states[idx].trim_done {
            let game_pids: Vec<u32> = self.states.iter().filter(|s| s.active).map(|s| s.pid).collect();
            let n = self.sys.trim_memory(&list, self.pid_own, &game_pids);
            self.states[idx].trim_done = true;
            self.states[idx].trimmed_count = n;
        }
        self.sys.save_if_dirty();
        self.publish(idx);
        self.publish_system();
    }

    fn shutdown(&mut self) {
        for game in 0..self.states.len() {
            self.states[game].enabled = false;
            if self.states[game].active {
                self.restore_game(game);
            }
            self.states[game].last_state = 0;
        }
        self.sys.restore_all();
        self.sys.save_if_dirty();
        for game in 0..self.states.len() {
            self.publish(game);
        }
        self.publish_system();
    }

    /// Crash recovery: restore values written to the state file by a previous run.
    fn restore_pending(&mut self, rec: OptimizerPendingRestore) {
        let key = rec.game.clone().unwrap_or_default();
        let mut failed = false;
        let mut err = 0u32;

        if rec.power_plan_changed {
            let hex = normalize_plan_guid(&rec.original_power_plan);
            if let Err(e) = restore_power_plan_hex(&hex) {
                failed = true;
                err = if e == 0 { ERROR_INVALID_PARAMETER } else { e };
            }
        }
        if rec.pid > 0 {
            if let Some(h) = open_game(rec.pid) {
                if same_exe(h, &rec.name) {
                    unsafe {
                        if rec.io_changed {
                            if let Some(a) = api() {
                                let mut io = rec.original_io as u32;
                                (a.nt_set_info)(raw(h), PROCESS_IO_PRIORITY_CLASS, &mut io as *mut u32 as *mut c_void, 4);
                            }
                        }
                        if rec.memory_changed {
                            mem_set(h, rec.original_memory as u32);
                        }
                        if rec.class_changed && SetPriorityClass(h, PROCESS_CREATION_FLAGS(rec.original_class)).is_err() {
                            failed = true;
                            err = GetLastError().0;
                        }
                        let _ = CloseHandle(h);
                    }
                }
            }
        }
        if let Some(i) = self.states.iter().position(|s| s.key == key) {
            if failed {
                let label = self.states[i].name.clone();
                self.states[i].note = Some(format!(
                    "Windows could not put the {label} priority or power plan back after the last run (error {err})."
                ));
            } else {
                self.states[i].note = None;
            }
            self.publish(i);
        }
    }
}
