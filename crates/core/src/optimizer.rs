//! Game optimizer rules (Fortnite and Rocket League).
//!
//! What it does: while the game runs, raise the priority of the game process
//! (and its threads, I/O and memory priority) and lower the priority of Noraway
//! itself. For Rocket League it can also switch the Windows power plan to High
//! performance and put the old plan back after. Nothing else. No game file,
//! config or registry key is read or written, and the game process is never
//! injected, hooked or opened for memory access.
//!
//! This module is pure data and decisions. The Windows calls live in the app
//! crate.

use serde_json::Value;

use crate::types::{
    FortniteOptimizerSettings, GameOptimizerSettings, OptimizerActionItem, OptimizerGame,
    OptimizerGameId, OptimizerPendingRestore, OptimizerPhase, OptimizerPowerPlanStatus,
    OptimizerPriority, OptimizerStatus, RocketLeagueOptimizerSettings,
};

/// The Fortnite game process. The launcher (FortniteLauncher.exe) is not boosted.
pub const FORTNITE_MAIN_PROCESS: &str = "FortniteClient-Win64-Shipping.exe";
/// Known names of the Fortnite shipping game process, best match first.
pub const FORTNITE_PROCESS_NAMES: [&str; 3] = [
    FORTNITE_MAIN_PROCESS,
    "FortniteClient-Win64-Shipping_EAC.exe",
    "FortniteClient-Win64-Shipping_BE.exe",
];

/// The Rocket League game process (same exe name for the Steam and Epic builds).
pub const ROCKET_LEAGUE_MAIN_PROCESS: &str = "RocketLeague.exe";
/// Rocket League_EAC.exe is the Easy Anti-Cheat bootstrapper that starts the game.
pub const ROCKET_LEAGUE_PROCESS_NAMES: [&str; 2] = [ROCKET_LEAGUE_MAIN_PROCESS, "RocketLeague_EAC.exe"];

/// Valorant game process (Riot Client and the launcher are ignored).
pub const VALORANT_MAIN_PROCESS: &str = "VALORANT-Win64-Shipping.exe";
pub const VALORANT_PROCESS_NAMES: [&str; 2] = [VALORANT_MAIN_PROCESS, "VALORANT.exe"];

/// Counter-Strike 2 game process.
pub const CS2_MAIN_PROCESS: &str = "cs2.exe";
pub const CS2_PROCESS_NAMES: [&str; 1] = [CS2_MAIN_PROCESS];

/// Apex Legends game process (DirectX 11 first, then the DirectX 12 build).
pub const APEX_MAIN_PROCESS: &str = "r5apex.exe";
pub const APEX_PROCESS_NAMES: [&str; 2] = [APEX_MAIN_PROCESS, "r5apex_dx12.exe"];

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

pub fn process_names_for_game(game: OptimizerGameId) -> &'static [&'static str] {
    match game {
        OptimizerGameId::RocketLeague => &ROCKET_LEAGUE_PROCESS_NAMES,
        OptimizerGameId::Fortnite => &FORTNITE_PROCESS_NAMES,
        OptimizerGameId::Valorant => &VALORANT_PROCESS_NAMES,
        OptimizerGameId::Cs2 => &CS2_PROCESS_NAMES,
        OptimizerGameId::Apex => &APEX_PROCESS_NAMES,
    }
}

pub fn main_process_for_game(game: OptimizerGameId) -> &'static str {
    match game {
        OptimizerGameId::RocketLeague => ROCKET_LEAGUE_MAIN_PROCESS,
        OptimizerGameId::Fortnite => FORTNITE_MAIN_PROCESS,
        OptimizerGameId::Valorant => VALORANT_MAIN_PROCESS,
        OptimizerGameId::Cs2 => CS2_MAIN_PROCESS,
        OptimizerGameId::Apex => APEX_MAIN_PROCESS,
    }
}

pub fn is_game_process_name(game: OptimizerGameId, name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    process_names_for_game(game)
        .iter()
        .any(|n| n.to_lowercase() == lower)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
}

/// Pick the game process out of a process list (by exe name only).
/// The main name wins, then the EAC and BE variants. Launchers are ignored.
pub fn match_game_process(game: OptimizerGameId, list: &[ProcessEntry]) -> Option<ProcessEntry> {
    let names = process_names_for_game(game);
    let mut best: Option<(usize, &ProcessEntry)> = None;
    for p in list {
        let lower = p.name.trim().to_lowercase();
        let Some(rank) = names.iter().position(|n| n.to_lowercase() == lower) else {
            continue;
        };
        match best {
            Some((best_rank, best_p)) if rank > best_rank || (rank == best_rank && p.pid >= best_p.pid) => {}
            _ => best = Some((rank, p)),
        }
    }
    best.map(|(_, p)| p.clone())
}

// ---------- priority values ----------

pub fn target_priority_class(choice: OptimizerPriority) -> u32 {
    match choice {
        OptimizerPriority::AboveNormal => PRIORITY_CLASS_ABOVE_NORMAL,
        OptimizerPriority::High => PRIORITY_CLASS_HIGH,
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

pub fn normalize_optimizer_settings(raw: Option<&Value>) -> FortniteOptimizerSettings {
    let base = FortniteOptimizerSettings::default();
    let Some(r) = raw.and_then(as_obj) else {
        return base;
    };
    FortniteOptimizerSettings {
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
    }
}

pub fn normalize_rocket_league_optimizer_settings(
    raw: Option<&Value>,
) -> RocketLeagueOptimizerSettings {
    let base = RocketLeagueOptimizerSettings::default();
    let common = normalize_optimizer_settings(raw);
    let power_plan = raw
        .and_then(as_obj)
        .and_then(|r| r.get("powerPlan"))
        .and_then(Value::as_bool)
        .unwrap_or(base.power_plan);
    RocketLeagueOptimizerSettings {
        enabled: common.enabled,
        priority: common.priority,
        io_memory: common.io_memory,
        lower_noraway: common.lower_noraway,
        power_plan,
    }
}

pub fn normalize_pending_restore(
    raw: Option<&Value>,
    fallback_game: OptimizerGameId,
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
    let game = match r.get("game").and_then(Value::as_str) {
        Some("rocket-league") => OptimizerGameId::RocketLeague,
        Some("fortnite") => OptimizerGameId::Fortnite,
        Some("valorant") => OptimizerGameId::Valorant,
        Some("cs2") => OptimizerGameId::Cs2,
        Some("apex") => OptimizerGameId::Apex,
        _ => fallback_game,
    };
    let plan_hex = normalize_plan_guid(r.get("originalPowerPlan").and_then(Value::as_str).unwrap_or(""));
    let plan_changed = game == OptimizerGameId::RocketLeague
        && r.get("powerPlanChanged").and_then(Value::as_bool).unwrap_or(false)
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

// ---------- status model for the UI ----------

pub fn optimizer_actions(
    game_id: OptimizerGameId,
    settings: &GameOptimizerSettings,
    game: Option<&OptimizerGame>,
    active: bool,
) -> Vec<OptimizerActionItem> {
    let label = game_id.label();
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
    if game_id == OptimizerGameId::RocketLeague && settings.power_plan {
        list.push(OptimizerActionItem {
            label: "Switch the Windows power plan to High performance".to_string(),
            done: active && game.map(|g| g.plan_changed).unwrap_or(false),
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
    pub game_id: OptimizerGameId,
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
    if input.game_id != OptimizerGameId::RocketLeague {
        return None;
    }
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
    let label = i.game_id.label();
    let target_class = target_priority_class(i.settings.priority);
    let power_plan = power_plan_status(&i, active, i.game.as_ref());
    let mut note = i.note.clone().unwrap_or_default();
    if note.is_empty() {
        if !i.settings.enabled {
            note = "Off. Noraway watches nothing and changes no priority.".to_string();
        } else if i.phase == OptimizerPhase::Watching {
            note = format!("Watching for {label}. Nothing is changed until the game starts.");
        } else if active {
            note = format!(
                "{label} is running. Noraway keeps these values only while the game runs."
            );
        }
    }
    OptimizerStatus {
        game_id: i.game_id,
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
        actions: optimizer_actions(i.game_id, &i.settings, i.game.as_ref(), active),
        admin_required: i.admin_required,
        error_code: i.error_code,
        power_plan_supported: i.game_id == OptimizerGameId::RocketLeague,
        power_plan,
        note,
    }
}

pub fn empty_optimizer_status(
    game_id: OptimizerGameId,
    settings: &GameOptimizerSettings,
) -> OptimizerStatus {
    build_optimizer_status(OptimizerStatusInput {
        game_id,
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
    let label = status.game_id.label();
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
        }
    }

    #[test]
    fn picks_main_process_first() {
        let list = vec![
            entry(10, "FortniteClient-Win64-Shipping_BE.exe"),
            entry(20, "FortniteClient-Win64-Shipping.exe"),
            entry(30, "FortniteLauncher.exe"),
            entry(40, "EpicGamesLauncher.exe"),
        ];
        let hit = match_game_process(OptimizerGameId::Fortnite, &list).unwrap();
        assert_eq!(hit.pid, 20);
        assert_eq!(hit.name, "FortniteClient-Win64-Shipping.exe");
    }

    #[test]
    fn picks_rocket_league_and_skips_launchers() {
        let list = vec![
            entry(1, "steam.exe"),
            entry(2, "EpicGamesLauncher.exe"),
            entry(3, "RocketLeague_EAC.exe"),
            entry(4, "rocketleague.exe"),
        ];
        let hit = match_game_process(OptimizerGameId::RocketLeague, &list).unwrap();
        assert_eq!(hit.pid, 4);
        assert!(match_game_process(OptimizerGameId::RocketLeague, &[entry(9, "steam.exe")]).is_none());
        assert!(match_game_process(OptimizerGameId::Fortnite, &[entry(9, "RocketLeague.exe")]).is_none());
    }

    #[test]
    fn picks_the_newer_games_by_exe_name_only() {
        let list = vec![
            entry(1, "RiotClientServices.exe"),
            entry(2, "VALORANT.exe"),
            entry(3, "VALORANT-Win64-Shipping.exe"),
            entry(4, "cs2.exe"),
            entry(5, "r5apex_dx12.exe"),
            entry(6, "r5apex.exe"),
            entry(7, "explorer.exe"),
        ];
        let val = match_game_process(OptimizerGameId::Valorant, &list).unwrap();
        assert_eq!(val.pid, 3);
        assert_eq!(val.name, "VALORANT-Win64-Shipping.exe");
        let cs2 = match_game_process(OptimizerGameId::Cs2, &list).unwrap();
        assert_eq!(cs2.pid, 4);
        let apex = match_game_process(OptimizerGameId::Apex, &list).unwrap();
        assert_eq!(apex.pid, 6);
        assert_eq!(apex.name, "r5apex.exe");
        // No cross-matching between games.
        assert!(match_game_process(OptimizerGameId::Valorant, &[entry(9, "cs2.exe")]).is_none());
        assert!(match_game_process(OptimizerGameId::Cs2, &[entry(9, "VALORANT.exe")]).is_none());
        assert!(match_game_process(OptimizerGameId::Apex, &[entry(9, "cs2.exe")]).is_none());
        assert!(match_game_process(OptimizerGameId::Fortnite, &[entry(9, "r5apex.exe")]).is_none());
        assert_eq!(process_names_for_game(OptimizerGameId::Valorant).len(), 2);
        assert_eq!(main_process_for_game(OptimizerGameId::Cs2), "cs2.exe");
        assert_eq!(main_process_for_game(OptimizerGameId::Apex), "r5apex.exe");
    }

    #[test]
    fn pending_restore_understands_the_new_game_ids() {
        for (name, id) in [
            ("valorant", OptimizerGameId::Valorant),
            ("cs2", OptimizerGameId::Cs2),
            ("apex", OptimizerGameId::Apex),
        ] {
            let raw = serde_json::json!({
                "game": name, "pid": 55, "name": "game.exe", "originalClass": 32, "classChanged": true
            });
            let rec = normalize_pending_restore(Some(&raw), OptimizerGameId::Fortnite).unwrap();
            assert_eq!(rec.game, Some(id));
            assert!(!rec.power_plan_changed, "only Rocket League has a power plan");
        }
    }

    #[test]
    fn priority_names_match_windows_classes() {
        assert_eq!(priority_class_name(0x80), "High");
        assert_eq!(priority_class_name(0x8000), "Above normal");
        assert_eq!(priority_class_name(0x20), "Normal");
        assert_eq!(priority_class_name(0x4000), "Below normal");
        assert_eq!(target_priority_class(OptimizerPriority::AboveNormal), 0x8000);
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
    fn settings_and_pending_restore_normalize() {
        let raw = serde_json::json!({
            "enabled": true, "priority": "above-normal", "ioMemory": false, "lowerNoraway": true, "powerPlan": true
        });
        let rl = normalize_rocket_league_optimizer_settings(Some(&raw));
        assert!(rl.enabled);
        assert_eq!(rl.priority, OptimizerPriority::AboveNormal);
        assert!(!rl.io_memory);
        assert!(rl.power_plan);
        let fnite = normalize_optimizer_settings(Some(&raw));
        assert!(fnite.enabled);
        assert_eq!(fnite.priority, OptimizerPriority::AboveNormal);

        let pending = serde_json::json!({
            "game": "rocket-league", "pid": 4242, "name": "RocketLeague.exe", "originalClass": 32,
            "classChanged": true, "ioChanged": false, "originalIo": -1, "memoryChanged": false,
            "originalMemory": -1, "powerPlanChanged": true,
            "originalPowerPlan": "{381b4222-f694-41f0-9685-ff5bb260df2e}"
        });
        let rec = normalize_pending_restore(Some(&pending), OptimizerGameId::Fortnite).unwrap();
        assert_eq!(rec.game, Some(OptimizerGameId::RocketLeague));
        assert_eq!(rec.pid, 4242);
        assert!(rec.power_plan_changed);
        assert_eq!(rec.original_power_plan, POWER_PLAN_BALANCED);
        assert!(normalize_pending_restore(Some(&serde_json::json!({"pid": 0, "name": "x"})), OptimizerGameId::Fortnite).is_none());
        assert!(normalize_pending_restore(None, OptimizerGameId::Fortnite).is_none());
    }

    #[test]
    fn pending_restore_needs_same_pid_and_name() {
        let rec = OptimizerPendingRestore {
            game: Some(OptimizerGameId::Fortnite),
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
        let s = GameOptimizerSettings::from(&RocketLeagueOptimizerSettings::default());
        let off = empty_optimizer_status(OptimizerGameId::RocketLeague, &s);
        assert_eq!(off.phase, OptimizerPhase::Off);
        assert_eq!(off.note, "Off. Noraway watches nothing and changes no priority.");
        assert!(off.power_plan.is_some());
        assert!(off.power_plan.as_ref().unwrap().current == "Off");

        let mut on = s.clone();
        on.enabled = true;
        let watching = build_optimizer_status(OptimizerStatusInput {
            game_id: OptimizerGameId::RocketLeague,
            settings: on,
            phase: OptimizerPhase::Watching,
            game: None,
            noraway_priority: None,
            admin_required: false,
            error_code: None,
            note: None,
        });
        assert_eq!(watching.note, "Watching for Rocket League. Nothing is changed until the game starts.");
        assert_eq!(watching.actions.len(), 6); // class, threads, io, mem, own, put back (power plan off)
        assert!(watching.power_plan.unwrap().wanted == false);
    }
}
