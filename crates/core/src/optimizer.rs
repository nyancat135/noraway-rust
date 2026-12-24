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
//! This module is pure data and decisions. The Windows calls live in the app
//! crate, and the game catalog and process matching live in `games`.

use serde_json::Value;

use crate::types::{
    GameOptimizerSettings, OptimizerActionItem, OptimizerGame, OptimizerPendingRestore, OptimizerPhase,
    OptimizerPowerPlanStatus, OptimizerPriority, OptimizerStatus,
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
/// (optimizer on, High priority, I/O and memory on, lower Noraway on).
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
    if settings.power_plan {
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
            note = "Off. Noraway watches nothing and changes no priority.".to_string();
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
    fn settings_default_to_on_and_normalize() {
        // No saved settings: optimized while the game runs.
        let base = normalize_optimizer_settings(None);
        assert!(base.enabled);
        assert_eq!(base.priority, OptimizerPriority::High);
        assert!(base.io_memory);
        assert!(base.lower_noraway);
        assert!(!base.power_plan);

        let raw = serde_json::json!({
            "enabled": false, "priority": "above-normal", "ioMemory": false, "lowerNoraway": false, "powerPlan": true
        });
        let g = normalize_optimizer_settings(Some(&raw));
        assert!(!g.enabled);
        assert_eq!(g.priority, OptimizerPriority::AboveNormal);
        assert!(!g.io_memory);
        assert!(!g.lower_noraway);
        assert!(g.power_plan);
        // Bad priority text falls back to High.
        let bad = normalize_optimizer_settings(Some(&serde_json::json!({ "priority": "realtime" })));
        assert_eq!(bad.priority, OptimizerPriority::High);
        assert!(bad.enabled);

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
        assert_eq!(off.note, "Off. Noraway watches nothing and changes no priority.");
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
}
