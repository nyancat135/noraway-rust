//! Game optimizer rules for every game in the catalog and every installed game
//! that Noraway finds in the Steam and Epic libraries.
//!
//! What it does: while the game runs, raise the priority of the game process
//! (and its threads, I/O and memory priority) and lower the priority of Noraway
//! itself. It can also switch the Windows power plan to High performance and
//! put the old plan back after. Nothing else. No game file is written, no game
//! config or registry key is changed, and the game process is never injected,
//! hooked or opened for memory access.
//!
//! Every optimizer switch starts off and nothing is applied on its own. When a
//! game starts and the app sees it running, the app asks "Do you want to
//! optimize <game>?". Only Yes turns the optimizer switches for that game on;
//! No changes nothing and the question is not asked again for that running
//! session. `AskState` and `switch_all_optimizers_off` hold that logic here so
//! it can be unit tested on any system.
//!
//! This module is pure data and decisions. The Windows calls live in the app
//! crate, and the game catalog and process matching live in `games`.

use serde_json::Value;

use crate::types::{
    GameOptimizerSettings, HelperApp, HelperGroup, OptimizerActionItem, OptimizerGame, OptimizerPendingRestore,
    OptimizerPhase, OptimizerPowerPlanStatus, OptimizerPriority, OptimizerStatus, PersistedState,
};

pub use crate::games::{ProcessEntry, match_game_process, match_rule_process};

pub const PRIORITY_CLASS_IDLE: u32 = 0x40;
pub const PRIORITY_CLASS_BELOW_NORMAL: u32 = 0x4000;
pub const PRIORITY_CLASS_NORMAL: u32 = 0x20;
pub const PRIORITY_CLASS_ABOVE_NORMAL: u32 = 0x8000;
pub const PRIORITY_CLASS_HIGH: u32 = 0x80;
pub const PRIORITY_CLASS_REALTIME: u32 = 0x100;

/// Windows error codes that matter here.
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_INVALID_PARAMETER: u32 = 87;

/// Windows power scheme GUIDs (32 hex chars, no dashes).
pub const POWER_PLAN_HIGH_PERFORMANCE: &str = "8c5e7fdae8bf4a969a85a6e23a8c635c";
pub const POWER_PLAN_BALANCED: &str = "381b4222f69441f09685ff5bb260df2e";
pub const POWER_PLAN_POWER_SAVER: &str = "a184130835414fabbc81f71556f20b4a";
pub const POWER_PLAN_ULTIMATE: &str = "e9a42b02d5df448daa0003f14749eb61";

/// IO_PRIORITY_HIGH and MEMORY_PRIORITY_HIGH.
pub const IO_PRIORITY_HIGH: u32 = 3;
pub const MEMORY_PRIORITY_HIGH: u32 = 5;

// ---------- helper apps the user can suspend while a game runs ----------

/// The helper programs the optimizer may suspend while a game runs. Only exe
/// names from this list are ever suspended, and the user can untick any of
/// them. Anti-cheat services are never in this list and are refused by name.
pub const HELPER_APPS: [HelperApp; 12] = [
    HelperApp { id: "explorer", name: "Windows Explorer", group: HelperGroup::Explorer, exes: &["explorer.exe"] },
    HelperApp { id: "chrome", name: "Google Chrome", group: HelperGroup::Browser, exes: &["chrome.exe"] },
    HelperApp { id: "firefox", name: "Firefox", group: HelperGroup::Browser, exes: &["firefox.exe"] },
    HelperApp { id: "edge", name: "Microsoft Edge", group: HelperGroup::Browser, exes: &["msedge.exe"] },
    HelperApp { id: "opera", name: "Opera", group: HelperGroup::Browser, exes: &["opera.exe"] },
    HelperApp { id: "brave", name: "Brave", group: HelperGroup::Browser, exes: &["brave.exe"] },
    HelperApp {
        id: "steam",
        name: "Steam",
        group: HelperGroup::Launcher,
        exes: &["steam.exe", "steamwebhelper.exe", "steamservice.exe"],
    },
    HelperApp {
        id: "epic",
        name: "Epic Games Launcher",
        group: HelperGroup::Launcher,
        exes: &["EpicGamesLauncher.exe", "EpicWebHelper.exe"],
    },
    HelperApp { id: "battlenet", name: "Battle.net", group: HelperGroup::Launcher, exes: &["Battle.net.exe", "Agent.exe"] },
    HelperApp {
        id: "ea",
        name: "EA app",
        group: HelperGroup::Launcher,
        exes: &["EADesktop.exe", "EABackgroundService.exe", "Origin.exe"],
    },
    HelperApp {
        id: "ubisoft",
        name: "Ubisoft Connect",
        group: HelperGroup::Launcher,
        exes: &["UbisoftConnect.exe", "upc.exe"],
    },
    HelperApp {
        id: "gog",
        name: "GOG Galaxy",
        group: HelperGroup::Launcher,
        exes: &["GalaxyClient.exe", "GalaxyClientService.exe"],
    },
];

pub fn helper_app(id: &str) -> Option<&'static HelperApp> {
    HELPER_APPS.iter().find(|a| a.id == id)
}

/// Helper app that owns this exe name (case-insensitive).
pub fn helper_app_for_exe(exe: &str) -> Option<&'static HelperApp> {
    HELPER_APPS
        .iter()
        .find(|a| a.exes.iter().any(|e| e.eq_ignore_ascii_case(exe)))
}

/// True when this game wants this helper app suspended (toggle on and app ticked).
pub fn helper_selected(settings: &GameOptimizerSettings, id: &str) -> bool {
    settings.suspend_helpers && !settings.helper_skip.iter().any(|s| s == id)
}

/// Anti-cheat and protection services. Noraway never suspends, trims or changes these.
pub fn is_anticheat_process(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    const EXACT: [&str; 5] = ["vgc.exe", "vgtray.exe", "xhunter1.exe", "pnkbstra.exe", "pnkbstrb.exe"];
    if EXACT.contains(&n.as_str()) {
        return true;
    }
    const PREFIXES: [&str; 8] = [
        "easyanticheat",
        "beservice",
        "beclient",
        "battleye",
        "bedaisy",
        "pnkbstr",
        "nprotect",
        "gameguard",
    ];
    PREFIXES.iter().any(|p| n.starts_with(p))
}

/// Windows processes that must never be trimmed or suspended.
pub fn is_system_process(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    const SKIP: [&str; 34] = [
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
        "msmpeng.exe",
        "securityhealthservice.exe",
        "nissrv.exe",
        "sgrmbroker.exe",
    ];
    SKIP.contains(&n.as_str())
}

/// Safe process ids for one EmptyWorkingSet pass: no system process, no
/// anti-cheat, no helper app, not Noraway, not the game itself, and nothing
/// that is suspended right now.
pub fn trim_pids(
    processes: &[ProcessEntry],
    own_pid: u32,
    game_pids: &[u32],
    suspended_pids: &[u32],
) -> Vec<u32> {
    let mut out = Vec::new();
    for p in processes {
        if p.pid <= 4 || p.pid == own_pid || game_pids.contains(&p.pid) || suspended_pids.contains(&p.pid) {
            continue;
        }
        if is_system_process(&p.name) || is_anticheat_process(&p.name) || helper_app_for_exe(&p.name).is_some() {
            continue;
        }
        if !out.contains(&p.pid) {
            out.push(p.pid);
        }
    }
    out
}

/// One-line PC kind for the screen (based on a battery being present).
pub fn pc_kind_label(has_battery: bool) -> &'static str {
    if has_battery { "Laptop" } else { "Desktop" }
}

// ---------- powercfg helpers ----------

/// Extract the scheme GUID (32 lower-case hex chars) from `powercfg /getactivescheme` output.
pub fn parse_powercfg_guid(output: &str) -> Option<String> {
    for raw in output.split_whitespace() {
        let cleaned: String = raw
            .trim_matches(|c| c == '{' || c == '}' || c == ',' || c == ';' || c == '.')
            .chars()
            .filter(|c| *c != '-')
            .collect();
        if cleaned.len() == 32 && cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(normalize_plan_guid(&cleaned));
        }
    }
    None
}

/// Dashed GUID text that `powercfg /setactive` accepts, or None for a bad value.
pub fn format_plan_for_powercfg(hex: &str) -> Option<String> {
    let h = normalize_plan_guid(hex);
    if h.len() != 32 {
        return None;
    }
    Some(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
}

// ---------- priority values ----------

pub fn target_priority_class(choice: OptimizerPriority) -> u32 {
    match choice {
        OptimizerPriority::AboveNormal => PRIORITY_CLASS_ABOVE_NORMAL,
        OptimizerPriority::High => PRIORITY_CLASS_HIGH,
    }
}

/// Order of the Windows priority classes: higher means more CPU time first.
/// The class numbers are flags, so they must be ranked, not compared as numbers.
pub fn priority_rank(class: u32) -> u8 {
    match class {
        PRIORITY_CLASS_REALTIME => 5,
        PRIORITY_CLASS_HIGH => 4,
        PRIORITY_CLASS_ABOVE_NORMAL => 3,
        PRIORITY_CLASS_NORMAL => 2,
        PRIORITY_CLASS_BELOW_NORMAL => 1,
        PRIORITY_CLASS_IDLE => 0,
        _ => 2,
    }
}

pub fn priority_class_name(class: u32) -> String {
    match class {
        PRIORITY_CLASS_REALTIME => "Realtime".to_string(),
        PRIORITY_CLASS_HIGH => "High".to_string(),
        PRIORITY_CLASS_ABOVE_NORMAL => "Above normal".to_string(),
        PRIORITY_CLASS_NORMAL => "Normal".to_string(),
        PRIORITY_CLASS_BELOW_NORMAL => "Below normal".to_string(),
        PRIORITY_CLASS_IDLE => "Idle".to_string(),
        other if other > 0 => format!("Class 0x{other:x}"),
        _ => "Unknown".to_string(),
    }
}

/// Windows error code -> short, honest text.
pub fn describe_optimizer_error(code: Option<u32>) -> String {
    match code {
        Some(ERROR_ACCESS_DENIED) => "Windows refused the priority change (access denied). Start Noraway as administrator to allow it.".to_string(),
        Some(ERROR_INVALID_PARAMETER) => "Windows rejected the priority value (invalid parameter).".to_string(),
        Some(c) if c != 0 => format!("Windows returned error {c}."),
        _ => String::new(),
    }
}

pub fn needs_admin(code: Option<u32>) -> bool {
    code == Some(ERROR_ACCESS_DENIED)
}

// ---------- power plan values ----------

/// Normalize a power scheme GUID to 32 lower-case hex chars (accepts dashes and braces).
pub fn normalize_plan_guid(raw: &str) -> String {
    raw.trim()
        .trim_matches(|c| c == '{' || c == '}')
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub fn power_plan_name(guid: Option<&str>) -> &'static str {
    let g = normalize_plan_guid(guid.unwrap_or(""));
    match g.as_str() {
        POWER_PLAN_HIGH_PERFORMANCE => "High performance",
        POWER_PLAN_BALANCED => "Balanced",
        POWER_PLAN_POWER_SAVER => "Power saver",
        POWER_PLAN_ULTIMATE => "Ultimate Performance",
        "" => "Not read",
        _ if g.len() == 32 => "Custom plan",
        _ => "Not read",
    }
}

// ---------- settings normalization ----------

fn as_obj(raw: &Value) -> Option<&serde_json::Map<String, Value>> {
    raw.as_object()
}

/// Clean one game's saved optimizer settings. Missing fields take the default
/// (optimizer off, High priority, I/O and memory on, lower Noraway on).
pub fn normalize_optimizer_settings(raw: Option<&Value>) -> GameOptimizerSettings {
    let base = GameOptimizerSettings::default();
    let Some(r) = raw.and_then(as_obj) else {
        return base;
    };
    GameOptimizerSettings {
        enabled: r.get("enabled").and_then(Value::as_bool).unwrap_or(base.enabled),
        priority: match r.get("priority").and_then(Value::as_str) {
            Some("above-normal") => OptimizerPriority::AboveNormal,
            Some("high") => OptimizerPriority::High,
            _ => base.priority,
        },
        io_memory: r.get("ioMemory").and_then(Value::as_bool).unwrap_or(base.io_memory),
        lower_noraway: r
            .get("lowerNoraway")
            .and_then(Value::as_bool)
            .unwrap_or(base.lower_noraway),
        power_plan: r.get("powerPlan").and_then(Value::as_bool).unwrap_or(base.power_plan),
        suspend_helpers: r
            .get("suspendHelpers")
            .and_then(Value::as_bool)
            .unwrap_or(base.suspend_helpers),
        helper_skip: {
            let mut list: Vec<String> = Vec::new();
            if let Some(arr) = r.get("helperSkip").and_then(Value::as_array) {
                for v in arr {
                    if let Some(id) = v.as_str() {
                        if helper_app(id).is_some() && !list.iter().any(|s| s == id) {
                            list.push(id.to_string());
                        }
                    }
                }
            }
            list
        },
        trim_memory: r.get("trimMemory").and_then(Value::as_bool).unwrap_or(base.trim_memory),
        net_tcp_nodelay: r
            .get("netTcpNodelay")
            .and_then(Value::as_bool)
            .unwrap_or(base.net_tcp_nodelay),
        net_disable_netbios: r
            .get("netDisableNetbios")
            .and_then(Value::as_bool)
            .unwrap_or(base.net_disable_netbios),
        net_disable_llmnr: r
            .get("netDisableLlmnr")
            .and_then(Value::as_bool)
            .unwrap_or(base.net_disable_llmnr),
    }
}

pub fn normalize_pending_restore(
    raw: Option<&Value>,
    fallback_game: &str,
) -> Option<OptimizerPendingRestore> {
    let r = raw.and_then(as_obj)?;
    let pid = r.get("pid").and_then(Value::as_u64)?;
    if pid == 0 || pid > u32::MAX as u64 {
        return None;
    }
    let name = r.get("name").and_then(Value::as_str).unwrap_or("");
    if name.is_empty() {
        return None;
    }
    let game = r
        .get("game")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|k| crate::games::valid_key(k))
        .unwrap_or(fallback_game)
        .to_string();
    let plan_hex = normalize_plan_guid(r.get("originalPowerPlan").and_then(Value::as_str).unwrap_or(""));
    let plan_changed = r.get("powerPlanChanged").and_then(Value::as_bool).unwrap_or(false)
        && plan_hex.len() == 32;
    let orig_class = r.get("originalClass").and_then(Value::as_u64).unwrap_or(0) as u32;
    Some(OptimizerPendingRestore {
        game: Some(game),
        pid: pid as u32,
        name: name.to_string(),
        original_class: if orig_class == 0 {
            PRIORITY_CLASS_NORMAL
        } else {
            orig_class
        },
        class_changed: r.get("classChanged").and_then(Value::as_bool).unwrap_or(false),
        io_changed: r.get("ioChanged").and_then(Value::as_bool).unwrap_or(false),
        original_io: r.get("originalIo").and_then(Value::as_i64).unwrap_or(-1),
        memory_changed: r.get("memoryChanged").and_then(Value::as_bool).unwrap_or(false),
        original_memory: r.get("originalMemory").and_then(Value::as_i64).unwrap_or(-1),
        power_plan_changed: plan_changed,
        original_power_plan: if plan_changed { plan_hex } else { String::new() },
    })
}

/// Decide what to do with a pending restore record from a previous run (crash path).
/// * `false` = clear: the process is gone or a different program now has that PID.
/// * `true`  = restore: the same game process is still running with the recorded name.
pub fn pending_restore_matches(record: &OptimizerPendingRestore, processes: &[ProcessEntry]) -> bool {
    processes.iter().any(|p| {
        p.pid == record.pid && p.name.trim().to_lowercase() == record.name.trim().to_lowercase()
    })
}

// ---------- ask before optimizing ----------

/// The question shown when a game starts and Noraway sees it running.
pub fn ask_question(game_name: &str) -> String {
    format!("Do you want to optimize {game_name}?")
}

/// Remembers which running games the user already answered (Yes or No) for
/// this running session, so the app asks once per game start. An answer is
/// forgotten as soon as the game stops running, so the next launch asks again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AskState {
    answered: Vec<String>,
}

impl AskState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop answers for games that are no longer running. Returns true when
    /// anything was dropped.
    pub fn sync(&mut self, running: &[String]) -> bool {
        let before = self.answered.len();
        self.answered.retain(|key| running.iter().any(|r| r == key));
        self.answered.len() != before
    }

    /// The first running game with no answer yet for this session.
    pub fn pending<'a>(&self, running: &'a [String]) -> Option<&'a str> {
        running
            .iter()
            .find(|key| !self.answered.iter().any(|a| a == *key))
            .map(String::as_str)
    }

    /// Remember the answer for one game (Yes or No) for this running session.
    pub fn answer(&mut self, key: &str) {
        if !self.answered.iter().any(|a| a == key) {
            self.answered.push(key.to_string());
        }
    }

    pub fn is_answered(&self, key: &str) -> bool {
        self.answered.iter().any(|a| a == key)
    }
}

/// Turn every optimizer switch off. Called when the app starts and after an
/// automatic game profile loads: every switch starts off and nothing is applied
/// on its own. The saved priority and extra-switch choices stay as they are.
/// Returns true when a switch was on and is now off.
pub fn switch_all_optimizers_off(state: &mut PersistedState) -> bool {
    let mut changed = false;
    for g in state.optimizer_games.values_mut() {
        if g.enabled {
            g.enabled = false;
            changed = true;
        }
    }
    changed
}

/// Turn the optimizer switch for every listed game on or off, the same as
/// pressing each game's switch. A game with no saved settings gets the default
/// settings with the switch set. The saved priority and the extra switches
/// (helper apps, memory trim, power plan, network tweaks) stay as they are.
/// Bad keys are skipped. Returns how many switches changed.
pub fn set_all_optimizers(state: &mut PersistedState, keys: &[String], on: bool) -> usize {
    let mut changed = 0;
    for key in keys {
        if !crate::games::valid_key(key) {
            continue;
        }
        let mut g = state.optimizer_for(key);
        if g.enabled != on {
            g.enabled = on;
            changed += 1;
        }
        state.set_optimizer_for(key, g);
    }
    changed
}

// ---------- status model for the UI ----------

pub fn optimizer_actions(
    game_name: &str,
    settings: &GameOptimizerSettings,
    game: Option<&OptimizerGame>,
    active: bool,
) -> Vec<OptimizerActionItem> {
    let label = game_name;
    let target = settings.priority.label();
    let mut list = vec![
        OptimizerActionItem {
            label: format!("Raise the {label} process priority to {target} (SetPriorityClass)"),
            done: active && game.map(|g| g.boosted).unwrap_or(false),
        },
        OptimizerActionItem {
            label: format!("Raise the {label} main thread priority to Above normal"),
            done: active && game.map(|g| g.thread_changed).unwrap_or(false),
        },
    ];
    if settings.io_memory {
        list.push(OptimizerActionItem {
            label: format!("Raise the {label} I/O priority to High"),
            done: active && game.map(|g| g.io_changed).unwrap_or(false),
        });
        list.push(OptimizerActionItem {
            label: format!("Raise the {label} memory priority to High"),
            done: active && game.map(|g| g.memory_changed).unwrap_or(false),
        });
    }
    if settings.lower_noraway {
        list.push(OptimizerActionItem {
            label: "Lower the Noraway app and helper priority to Below normal".to_string(),
            done: active && game.map(|g| g.lowered_own).unwrap_or(false),
        });
    }
    if settings.suspend_helpers {
        let n = if active { game.map(|g| g.helpers_suspended).unwrap_or(0) } else { 0 };
        list.push(OptimizerActionItem {
            label: if n > 0 {
                format!("Helper apps suspended ({n} process{}); they resume when the game closes", if n == 1 { "" } else { "es" })
            } else {
                "Suspend the helper apps you ticked while the game runs (never anti-cheat)".to_string()
            },
            done: active && n > 0,
        });
    }
    if settings.trim_memory {
        let n = if active { game.map(|g| g.memory_trimmed).unwrap_or(0) } else { 0 };
        list.push(OptimizerActionItem {
            label: if n > 0 {
                format!("Unused memory trimmed once at game start ({n} processes, EmptyWorkingSet)")
            } else {
                "Trim unused memory once when the game starts (EmptyWorkingSet)".to_string()
            },
            done: active && n > 0,
        });
    }
    if settings.power_plan {
        list.push(OptimizerActionItem {
            label: "Switch the Windows power plan to High performance".to_string(),
            done: active && game.map(|g| g.plan_changed).unwrap_or(false),
        });
    }
    if settings.net_tcp_nodelay {
        list.push(OptimizerActionItem {
            label: "Lower TCP delay: set TcpNoDelay and TcpAckFrequency to 1 on every interface".to_string(),
            done: active && game.map(|g| g.net_tcp).unwrap_or(false),
        });
    }
    if settings.net_disable_netbios {
        list.push(OptimizerActionItem {
            label: "Disable NetBIOS over TCP/IP on every interface".to_string(),
            done: active && game.map(|g| g.net_netbios).unwrap_or(false),
        });
    }
    if settings.net_disable_llmnr {
        list.push(OptimizerActionItem {
            label: "Disable LLMNR name lookup".to_string(),
            done: active && game.map(|g| g.net_llmnr).unwrap_or(false),
        });
    }
    list.push(OptimizerActionItem {
        label: format!(
            "Put every value back when {label} closes, the switch goes off, or Noraway closes"
        ),
        done: false,
    });
    list
}

#[derive(Clone, Debug)]
pub struct OptimizerStatusInput {
    pub game_key: String,
    pub game_name: String,
    pub settings: GameOptimizerSettings,
    pub phase: OptimizerPhase,
    pub game: Option<OptimizerGame>,
    pub noraway_priority: Option<String>,
    pub admin_required: bool,
    pub error_code: Option<u32>,
    pub note: Option<String>,
}

fn power_plan_status(
    input: &OptimizerStatusInput,
    active: bool,
    game: Option<&OptimizerGame>,
) -> Option<OptimizerPowerPlanStatus> {
    let wanted = input.settings.power_plan;
    let switched = active && game.map(|g| g.plan_changed).unwrap_or(false);
    let mut current = "Off";
    if wanted {
        if switched {
            current = "High performance";
        } else if active {
            current = "Not switched";
        } else if input.phase == OptimizerPhase::Off {
            current = "Off";
        } else {
            current = "High performance when the game starts";
        }
    }
    Some(OptimizerPowerPlanStatus {
        wanted,
        switched,
        current: current.to_string(),
        original: game
            .and_then(|g| g.original_plan.as_deref())
            .map(|p| power_plan_name(Some(p)).to_string()),
    })
}

pub fn build_optimizer_status(i: OptimizerStatusInput) -> OptimizerStatus {
    let active = i.phase == OptimizerPhase::Active && i.game.is_some();
    let label = i.game_name.as_str();
    let target_class = target_priority_class(i.settings.priority);
    let power_plan = power_plan_status(&i, active, i.game.as_ref());
    let mut note = i.note.clone().unwrap_or_default();
    if note.is_empty() {
        if !i.settings.enabled {
            note = "Off. Nothing is changed until a game starts and you press Yes.".to_string();
        } else if i.phase == OptimizerPhase::Watching {
            note = format!("Watching for {label}. Nothing is changed until the game starts.");
        } else if active {
            note = format!(
                "{label} is running. Noraway keeps these values only while the game runs."
            );
        }
    }
    let actions = optimizer_actions(label, &i.settings, i.game.as_ref(), active);
    OptimizerStatus {
        game_key: i.game_key,
        game_name: i.game_name,
        phase: i.phase,
        enabled: i.settings.enabled,
        active,
        game: i.game.clone(),
        target_priority: i.settings.priority.label().to_string(),
        target_class,
        noraway_priority: i.noraway_priority.unwrap_or_else(|| {
            if active && i.game.as_ref().map(|g| g.lowered_own).unwrap_or(false) {
                "Below normal".to_string()
            } else {
                "Normal".to_string()
            }
        }),
        actions,
        admin_required: i.admin_required,
        error_code: i.error_code,
        power_plan_supported: true,
        power_plan,
        note,
    }
}

pub fn empty_optimizer_status(
    game_key: &str,
    game_name: &str,
    settings: &GameOptimizerSettings,
) -> OptimizerStatus {
    build_optimizer_status(OptimizerStatusInput {
        game_key: game_key.to_string(),
        game_name: game_name.to_string(),
        settings: settings.clone(),
        phase: OptimizerPhase::Off,
        game: None,
        noraway_priority: None,
        admin_required: false,
        error_code: None,
        note: None,
    })
}

pub fn phase_label(status: &OptimizerStatus) -> String {
    let label = status.game_name.as_str();
    if status.admin_required {
        return "Needs administrator rights".to_string();
    }
    match status.phase {
        OptimizerPhase::Active => format!("Active · {label} found"),
        OptimizerPhase::Watching => format!("Watching for {label}"),
        OptimizerPhase::Error => "Priority change failed".to_string(),
        OptimizerPhase::Off => "Off".to_string(),
    }
}

pub fn io_label(value: Option<i64>) -> &'static str {
    match value {
        None => "Not read",
        Some(v) if v < 0 => "Not read",
        Some(v) if v >= 3 => "High",
        Some(2) => "Normal",
        Some(1) => "Low",
        Some(_) => "Very low",
    }
}

pub fn mem_label(value: Option<i64>) -> &'static str {
    match value {
        None => "Not read",
        Some(v) if v < 0 => "Not read",
        Some(v) if v >= 5 => "High",
        Some(4) => "Medium",
        Some(3) => "Low",
        Some(2) => "Very low",
        Some(_) => "Lowest",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pid: u32, name: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            name: name.to_string(),
            path: None,
        }
    }

    #[test]
    fn pending_restore_understands_game_keys() {
        for key in ["fortnite", "rocket-league", "valorant", "cs2", "apex", "roblox", "minecraft"] {
            let raw = serde_json::json!({
                "game": key, "pid": 55, "name": "game.exe", "originalClass": 32, "classChanged": true
            });
            let rec = normalize_pending_restore(Some(&raw), "fortnite").unwrap();
            assert_eq!(rec.game.as_deref(), Some(key));
            assert!(!rec.power_plan_changed);
        }
        // An unknown or missing game key falls back to the caller's key.
        let raw = serde_json::json!({ "game": "BAD KEY", "pid": 7, "name": "x.exe" });
        assert_eq!(normalize_pending_restore(Some(&raw), "roblox").unwrap().game.as_deref(), Some("roblox"));
    }

    #[test]
    fn priority_names_and_ranks_match_windows_classes() {
        assert_eq!(priority_class_name(0x80), "High");
        assert_eq!(priority_class_name(0x8000), "Above normal");
        assert_eq!(priority_class_name(0x20), "Normal");
        assert_eq!(priority_class_name(0x4000), "Below normal");
        assert_eq!(target_priority_class(OptimizerPriority::AboveNormal), 0x8000);
        // Ranks follow real priority order, not the flag numbers.
        assert!(priority_rank(PRIORITY_CLASS_HIGH) > priority_rank(PRIORITY_CLASS_ABOVE_NORMAL));
        assert!(priority_rank(PRIORITY_CLASS_ABOVE_NORMAL) > priority_rank(PRIORITY_CLASS_BELOW_NORMAL));
        assert!(priority_rank(PRIORITY_CLASS_BELOW_NORMAL) > priority_rank(PRIORITY_CLASS_IDLE));
    }

    #[test]
    fn describes_access_denied_honestly() {
        assert!(describe_optimizer_error(Some(5)).contains("administrator"));
        assert!(needs_admin(Some(5)));
        assert!(!needs_admin(Some(87)));
    }

    #[test]
    fn power_plan_names() {
        assert_eq!(power_plan_name(Some(POWER_PLAN_HIGH_PERFORMANCE)), "High performance");
        assert_eq!(
            power_plan_name(Some("{8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c}")),
            "High performance"
        );
        assert_eq!(power_plan_name(Some(POWER_PLAN_BALANCED)), "Balanced");
        assert_eq!(power_plan_name(None), "Not read");
        assert_eq!(normalize_plan_guid("{381B4222-F694-41F0-9685-FF5BB260DF2E}"), POWER_PLAN_BALANCED);
    }

    #[test]
    fn settings_default_to_off_and_normalize() {
        // No saved settings: every switch starts off, so nothing is applied on its own.
        let base = normalize_optimizer_settings(None);
        assert!(!base.enabled);
        assert_eq!(base.priority, OptimizerPriority::High);
        assert!(base.io_memory);
        assert!(base.lower_noraway);
        assert!(!base.power_plan);
        // Every extra action starts off: no silent changes.
        assert!(!base.suspend_helpers);
        assert!(base.helper_skip.is_empty());
        assert!(!base.trim_memory);
        assert!(!base.net_tcp_nodelay);
        assert!(!base.net_disable_netbios);
        assert!(!base.net_disable_llmnr);

        let raw = serde_json::json!({
            "enabled": true, "priority": "above-normal", "ioMemory": false, "lowerNoraway": false, "powerPlan": true
        });
        let g = normalize_optimizer_settings(Some(&raw));
        assert!(g.enabled);
        assert_eq!(g.priority, OptimizerPriority::AboveNormal);
        assert!(!g.io_memory);
        assert!(!g.lower_noraway);
        assert!(g.power_plan);
        // Bad priority text falls back to High; a missing switch to off.
        let bad = normalize_optimizer_settings(Some(&serde_json::json!({ "priority": "realtime" })));
        assert_eq!(bad.priority, OptimizerPriority::High);
        assert!(!bad.enabled);

        let pending = serde_json::json!({
            "game": "rocket-league", "pid": 4242, "name": "RocketLeague.exe", "originalClass": 32,
            "classChanged": true, "ioChanged": false, "originalIo": -1, "memoryChanged": false,
            "originalMemory": -1, "powerPlanChanged": true,
            "originalPowerPlan": "{381b4222-f694-41f0-9685-ff5bb260df2e}"
        });
        let rec = normalize_pending_restore(Some(&pending), "fortnite").unwrap();
        assert_eq!(rec.game.as_deref(), Some("rocket-league"));
        assert_eq!(rec.pid, 4242);
        assert!(rec.power_plan_changed);
        assert_eq!(rec.original_power_plan, POWER_PLAN_BALANCED);
        assert!(normalize_pending_restore(Some(&serde_json::json!({"pid": 0, "name": "x"})), "fortnite").is_none());
        assert!(normalize_pending_restore(None, "fortnite").is_none());
    }

    #[test]
    fn pending_restore_needs_same_pid_and_name() {
        let rec = OptimizerPendingRestore {
            game: Some("fortnite".to_string()),
            pid: 100,
            name: "FortniteClient-Win64-Shipping.exe".to_string(),
            ..Default::default()
        };
        assert!(pending_restore_matches(
            &rec,
            &[entry(100, "fortniteclient-win64-shipping.exe")]
        ));
        assert!(!pending_restore_matches(&rec, &[entry(100, "notepad.exe")]));
        assert!(!pending_restore_matches(&rec, &[entry(101, "FortniteClient-Win64-Shipping.exe")]));
    }

    #[test]
    fn status_notes_are_honest() {
        let off_settings = GameOptimizerSettings::off();
        let off = empty_optimizer_status("fortnite", "Fortnite", &off_settings);
        assert_eq!(off.phase, OptimizerPhase::Off);
        assert_eq!(off.game_key, "fortnite");
        assert_eq!(off.game_name, "Fortnite");
        assert_eq!(off.note, "Off. Nothing is changed until a game starts and you press Yes.");
        assert!(off.power_plan.is_some());
        assert!(off.power_plan.as_ref().unwrap().current == "Off");

        let mut on = off_settings.clone();
        on.enabled = true;
        let watching = build_optimizer_status(OptimizerStatusInput {
            game_key: "fortnite".into(),
            game_name: "Fortnite".into(),
            settings: on.clone(),
            phase: OptimizerPhase::Watching,
            game: None,
            noraway_priority: None,
            admin_required: false,
            error_code: None,
            note: None,
        });
        assert_eq!(watching.note, "Watching for Fortnite. Nothing is changed until the game starts.");
        assert_eq!(watching.actions.len(), 6); // class, threads, io, mem, own, put back (power plan off)
        assert!(!watching.power_plan.as_ref().unwrap().wanted);
        assert!(watching.power_plan_supported);

        // The power plan switch is offered for every game, not only Rocket League.
        on.power_plan = true;
        let with_plan = build_optimizer_status(OptimizerStatusInput {
            game_key: "roblox".into(),
            game_name: "Roblox".into(),
            settings: on,
            phase: OptimizerPhase::Watching,
            game: None,
            noraway_priority: None,
            admin_required: false,
            error_code: None,
            note: None,
        });
        assert_eq!(with_plan.actions.len(), 7);
        assert!(with_plan.actions.iter().any(|a| a.label.contains("power plan")));
        assert_eq!(phase_label(&with_plan), "Watching for Roblox");
    }

    #[test]
    fn asks_before_optimizing_once_per_running_session() {
        let running: Vec<String> = vec!["fortnite".into(), "roblox".into()];
        let mut ask = AskState::new();
        assert_eq!(ask_question("Fortnite"), "Do you want to optimize Fortnite?");
        assert_eq!(ask.pending(&running), Some("fortnite"));
        ask.answer("fortnite");
        assert!(ask.is_answered("fortnite"));
        assert_eq!(ask.pending(&running), Some("roblox"));
        ask.answer("roblox");
        assert_eq!(ask.pending(&running), None);
        // Fortnite closes: nothing is asked for the game still running, and the
        // next Fortnite launch asks again.
        assert!(ask.sync(&["roblox".to_string()]));
        assert!(!ask.is_answered("fortnite"));
        assert!(ask.is_answered("roblox"));
        assert_eq!(ask.pending(&running[..1]), Some("fortnite"));
        // Nothing running: nothing to ask.
        assert!(ask.sync(&[]));
        assert_eq!(ask.pending(&[]), None);
        assert!(!ask.sync(&[]));
    }

    #[test]
    fn all_switches_start_off_and_saved_choices_stay() {
        use crate::defaults::create_default_state;
        let mut state = create_default_state();
        let mut on = GameOptimizerSettings::default();
        assert!(!on.enabled);
        on.enabled = true;
        on.power_plan = true;
        on.priority = OptimizerPriority::AboveNormal;
        state.set_optimizer_for("fortnite", on);
        assert!(switch_all_optimizers_off(&mut state));
        let g = state.optimizer_for("fortnite");
        assert!(!g.enabled);
        assert!(g.power_plan);
        assert_eq!(g.priority, OptimizerPriority::AboveNormal);
        assert!(!switch_all_optimizers_off(&mut state));
    }

    #[test]
    fn turn_all_on_and_off_sets_every_switch_and_keeps_extra_choices() {
        use crate::defaults::create_default_state;
        let mut state = create_default_state();
        let keys: Vec<String> = crate::games::CATALOG.iter().map(|g| g.key.to_string()).collect();
        // One game already has saved extra choices and its switch on.
        let mut saved = GameOptimizerSettings::default();
        saved.enabled = true;
        saved.power_plan = true;
        saved.priority = OptimizerPriority::AboveNormal;
        state.set_optimizer_for("fortnite", saved);

        // Turn all on: every listed game is on, and only the switches that were
        // off count as changed.
        let changed = set_all_optimizers(&mut state, &keys, true);
        assert_eq!(changed, keys.len() - 1);
        assert!(keys.iter().all(|k| state.optimizer_for(k).enabled));
        // Saved extra choices stay as they were.
        let fortnite = state.optimizer_for("fortnite");
        assert!(fortnite.power_plan);
        assert_eq!(fortnite.priority, OptimizerPriority::AboveNormal);
        // A game with no saved settings gets the default extra switches.
        let cs2 = state.optimizer_for("cs2");
        assert!(!cs2.power_plan);
        assert!(!cs2.suspend_helpers);
        // A second press changes nothing.
        assert_eq!(set_all_optimizers(&mut state, &keys, true), 0);

        // Turn all off: every switch off, extra choices stay, bad keys skipped.
        let mut with_bad = keys.clone();
        with_bad.push("BAD KEY".to_string());
        let changed = set_all_optimizers(&mut state, &with_bad, false);
        assert_eq!(changed, keys.len());
        assert!(keys.iter().all(|k| !state.optimizer_for(k).enabled));
        assert!(state.optimizer_for("fortnite").power_plan);
        assert!(!state.optimizer_games.contains_key("BAD KEY"));
        assert_eq!(set_all_optimizers(&mut state, &keys, false), 0);
    }

    #[test]
    fn helper_apps_cover_the_requested_programs_and_can_be_unticked() {
        let ids: Vec<&str> = HELPER_APPS.iter().map(|a| a.id).collect();
        for want in ["explorer", "chrome", "firefox", "edge", "opera", "brave", "steam", "epic", "battlenet", "ea", "ubisoft", "gog"] {
            assert!(ids.contains(&want), "missing helper {want}");
        }
        assert!(helper_app_for_exe("CHROME.EXE").is_some());
        assert!(helper_app_for_exe("GalaxyClient.exe").is_some());
        assert!(helper_app_for_exe("FortniteClient-Win64-Shipping.exe").is_none());
        assert!(helper_app_for_exe("EasyAntiCheat.exe").is_none());

        let mut g = GameOptimizerSettings::default();
        assert!(!helper_selected(&g, "chrome"));
        g.suspend_helpers = true;
        assert!(helper_selected(&g, "chrome"));
        g.helper_skip = vec!["chrome".to_string()];
        assert!(!helper_selected(&g, "chrome"));
        assert!(helper_selected(&g, "steam"));

        // Saved helperSkip keeps only known helper ids, without duplicates.
        let raw = serde_json::json!({
            "suspendHelpers": true, "helperSkip": ["chrome", "chrome", "nope", 5, "steam"],
            "trimMemory": true, "netTcpNodelay": true, "netDisableNetbios": true, "netDisableLlmnr": true
        });
        let n = normalize_optimizer_settings(Some(&raw));
        assert!(n.suspend_helpers);
        assert_eq!(n.helper_skip, vec!["chrome".to_string(), "steam".to_string()]);
        assert!(n.trim_memory && n.net_tcp_nodelay && n.net_disable_netbios && n.net_disable_llmnr);
        assert!(!n.power_plan);
    }

    #[test]
    fn anti_cheat_and_system_processes_are_never_touched() {
        for name in ["EasyAntiCheat.exe", "EasyAntiCheat_EOS.exe", "BEService.exe", "BEService_x64.exe", "BEClient_x64.exe", "vgc.exe", "PnkBstrA.exe", "BattlEye.exe"] {
            assert!(is_anticheat_process(name), "{name} must be protected");
        }
        assert!(!is_anticheat_process("chrome.exe"));
        let processes = vec![
            entry(4, "System"),
            entry(500, "lsass.exe"),
            entry(501, "svchost.exe"),
            entry(502, "explorer.exe"),
            entry(503, "chrome.exe"),
            entry(504, "EasyAntiCheat.exe"),
            entry(505, "notepad.exe"),
            entry(506, "FortniteClient-Win64-Shipping.exe"),
            entry(507, "suspended.exe"),
            entry(1000, "Noraway.exe"),
        ];
        let pids = trim_pids(&processes, 1000, &[506], &[507]);
        assert_eq!(pids, vec![505]);
        assert_eq!(pc_kind_label(true), "Laptop");
        assert_eq!(pc_kind_label(false), "Desktop");
    }

    #[test]
    fn powercfg_guid_parsing_and_formatting() {
        let out = "Power Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)\r\n";
        assert_eq!(parse_powercfg_guid(out).as_deref(), Some(POWER_PLAN_HIGH_PERFORMANCE));
        assert_eq!(parse_powercfg_guid("no guid here"), None);
        assert_eq!(
            format_plan_for_powercfg(POWER_PLAN_HIGH_PERFORMANCE).as_deref(),
            Some("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")
        );
        assert_eq!(format_plan_for_powercfg("bad"), None);
        let raw = serde_json::json!({
            "pid": 7, "name": "x.exe", "powerPlanChanged": true, "originalPowerPlan": POWER_PLAN_HIGH_PERFORMANCE
        });
        let rec = normalize_pending_restore(Some(&raw), "fortnite").unwrap();
        assert!(rec.power_plan_changed);
        assert_eq!(rec.original_power_plan, POWER_PLAN_HIGH_PERFORMANCE);
    }
}
