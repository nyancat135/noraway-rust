//! Default state and migration of saved state files.
//!
//! Old state files may still hold macro settings (presets, sequences,
//! controller bindings, toggle key, mouse mode). Those fields are ignored on
//! purpose, so existing users keep their other settings and never crash.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::crosshair::{create_default_crosshair, migrate_crosshair};
use crate::optimizer::{normalize_optimizer_settings, normalize_pending_restore};
use crate::types::*;

pub const DEFAULT_DEVICE_NAME: &str = "Logitech PRO X SUPERLIGHT";

static UID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Short unique id, e.g. "profile-m5x1k2-3f9a".
pub fn uid(prefix: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let count = UID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut value = now ^ (count.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut rand = String::new();
    for _ in 0..4 {
        let digit = (value % 36) as u8;
        rand.push(if digit < 10 { (b'0' + digit) as char } else { (b'a' + digit - 10) as char });
        value /= 36;
    }
    format!("{prefix}-{:x}-{rand}", now / 1_000_000)
}

pub fn create_default_state() -> PersistedState {
    PersistedState {
        version: 1,
        // Empty until a name is entered on the welcome screen.
        profile_name: String::new(),
        started: false,
        mouse: MouseSettings {
            device_name: DEFAULT_DEVICE_NAME.to_string(),
            requested_rate_hz: 1000,
        },
        crosshair: create_default_crosshair(),
        optimize: false,
        optimizer_games: std::collections::BTreeMap::new(),
        optimizer_pending: std::collections::BTreeMap::new(),
        manual_games: Vec::new(),
        tools: crate::tools::ToolsState::default(),
        theme: crate::theme::ThemeState::default(),
        profiles: Vec::new(),
        active_profile_id: String::new(),
        default_profile_id: String::new(),
        tray: TraySettings::default(),
        auto_profiles: true,
        game_profiles: std::collections::BTreeMap::new(),
        session_log: crate::session::normalize_session_log(None),
        first_run_tour_done: false,
        update_check: UpdateCheckMode::Launch,
        last_update_check_unix: 0,
    }
}

fn field<T: DeserializeOwned>(obj: &serde_json::Map<String, Value>, name: &str) -> Option<T> {
    obj.get(name).and_then(|v| serde_json::from_value(v.clone()).ok())
}

/// Merge saved data over the defaults, so a missing or partial file never
/// blocks the app and older files keep working.
pub fn migrate_state(raw: Option<&Value>) -> PersistedState {
    let base = create_default_state();
    let Some(obj) = raw.and_then(Value::as_object) else {
        return base;
    };
    let mut s = base.clone();

    if let Some(name) = obj.get("profileName").and_then(Value::as_str) {
        // The welcome-screen name: trimmed and kept to 15 characters. Empty = not set yet.
        let cleaned: String = name.trim().chars().take(15).collect();
        s.profile_name = cleaned.trim_end().to_string();
    }
    if let Some(v) = field::<bool>(obj, "started") {
        s.started = v;
    }
    if let Some(v) = field::<bool>(obj, "optimize") {
        s.optimize = v;
    }

    // Mouse settings. Old macro-era fields (rawButtonInput, mode) are ignored.
    if let Some(mo) = obj.get("mouse").and_then(Value::as_object) {
        s.mouse = MouseSettings {
            device_name: mo
                .get("deviceName")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .unwrap_or(DEFAULT_DEVICE_NAME)
                .to_string(),
            requested_rate_hz: match mo.get("requestedRateHz").and_then(Value::as_f64).map(|v| v as u32) {
                Some(v) if REPORT_RATES.contains(&v) => v,
                _ => 1000,
            },
        };
    }

    s.crosshair = migrate_crosshair(obj.get("crosshair"));
    s.theme = crate::theme::normalize_theme(obj.get("theme"));
    if let Some(t) = obj.get("tray").and_then(Value::as_object) {
        s.tray = TraySettings {
            close_to_tray: t.get("closeToTray").and_then(Value::as_bool).unwrap_or(false),
            start_minimized: t.get("startMinimized").and_then(Value::as_bool).unwrap_or(false),
            start_with_windows: t.get("startWithWindows").and_then(Value::as_bool).unwrap_or(false),
        };
    }
    s.first_run_tour_done = obj.get("firstRunTourDone").and_then(Value::as_bool).unwrap_or(false);
    s.update_check = obj
        .get("updateCheck")
        .and_then(Value::as_str)
        .and_then(UpdateCheckMode::from_id)
        .unwrap_or(UpdateCheckMode::Launch);
    s.last_update_check_unix = obj.get("lastUpdateCheckUnix").and_then(Value::as_u64).unwrap_or(0);
    s.active_profile_id = obj
        .get("activeProfileId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    s.profiles = obj
        .get("profiles")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(crate::profiles::migrate_profile).collect())
        .unwrap_or_default();
    if !s.active_profile_id.is_empty() && !s.profiles.iter().any(|p| p.id == s.active_profile_id) {
        s.active_profile_id.clear();
    }
    s.default_profile_id = obj
        .get("defaultProfileId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    // A Default profile marker for a profile that no longer exists is dropped.
    if !s.default_profile_id.is_empty() && !s.profiles.iter().any(|p| p.id == s.default_profile_id) {
        s.default_profile_id.clear();
    }
    s.auto_profiles = obj
        .get("autoProfiles")
        .and_then(Value::as_bool)
        .unwrap_or(base.auto_profiles);
    s.game_profiles = obj
        .get("gameProfiles")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(key, value)| {
                    if !crate::games::valid_key(key) {
                        return None;
                    }
                    let id = value.as_str()?.trim();
                    if id.is_empty() {
                        return None;
                    }
                    Some((key.clone(), id.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    // A mapping to a profile that no longer exists is dropped.
    s.game_profiles.retain(|_, id| s.profiles.iter().any(|p| &p.id == id));
    s.session_log = crate::session::normalize_session_log(obj.get("sessionLog"));

    // Optimizer switches per game. New files store one map; old files stored
    // five separate sections. Saved switches load as they were saved, but the
    // app turns every optimizer switch off when it starts: nothing is applied
    // on its own, and every game starts with the ask question.
    const LEGACY_OPTIMIZERS: [(&str, &str); 5] = [
        ("optimizer", "fortnite"),
        ("rocketLeagueOptimizer", "rocket-league"),
        ("optimizerValorant", "valorant"),
        ("optimizerCs2", "cs2"),
        ("optimizerApex", "apex"),
    ];
    const LEGACY_RESTORES: [(&str, &str); 5] = [
        ("optimizerPendingRestore", "fortnite"),
        ("rocketLeaguePendingRestore", "rocket-league"),
        ("optimizerValorantPendingRestore", "valorant"),
        ("optimizerCs2PendingRestore", "cs2"),
        ("optimizerApexPendingRestore", "apex"),
    ];
    let mut games_map: std::collections::BTreeMap<String, GameOptimizerSettings> =
        std::collections::BTreeMap::new();
    if let Some(m) = obj.get("optimizerGames").and_then(Value::as_object) {
        for (key, value) in m {
            if crate::games::valid_key(key) {
                games_map.insert(key.clone(), normalize_optimizer_settings(Some(value)));
            }
        }
    } else {
        let mut any_on = false;
        let mut legacy = std::collections::BTreeMap::new();
        for (field, key) in LEGACY_OPTIMIZERS {
            if let Some(value) = obj.get(field) {
                let g = normalize_optimizer_settings(Some(value));
                any_on |= g.enabled;
                legacy.insert(key.to_string(), g);
            }
        }
        if any_on {
            games_map = legacy;
        }
    }
    s.optimizer_games = games_map;
    let mut pending_map: std::collections::BTreeMap<String, OptimizerPendingRestore> =
        std::collections::BTreeMap::new();
    if let Some(m) = obj.get("optimizerPending").and_then(Value::as_object) {
        for (key, value) in m {
            if crate::games::valid_key(key) {
                if let Some(rec) = normalize_pending_restore(Some(value), key) {
                    pending_map.insert(key.clone(), rec);
                }
            }
        }
    }
    for (field, key) in LEGACY_RESTORES {
        if let Some(value) = obj.get(field) {
            if let Some(rec) = normalize_pending_restore(Some(value), key) {
                pending_map.entry(key.to_string()).or_insert(rec);
            }
        }
    }
    s.optimizer_pending = pending_map;

    // Games added by hand: clean each entry and give it a free key.
    let mut manual: Vec<crate::games::ManualGame> = Vec::new();
    let mut taken: Vec<String> = crate::games::CATALOG.iter().map(|g| g.key.to_string()).collect();
    if let Some(list) = obj.get("manualGames").and_then(Value::as_array) {
        for item in list.iter().take(200) {
            let Some(mo) = item.as_object() else { continue };
            let name = mo.get("name").and_then(Value::as_str).unwrap_or("");
            let exe = mo.get("exe").and_then(Value::as_str).unwrap_or("");
            let folder = mo.get("folder").and_then(Value::as_str).unwrap_or("");
            let key = mo.get("key").and_then(Value::as_str).unwrap_or("");
            if let Some(game) = crate::games::normalize_manual_game(name, exe, folder, key, &taken) {
                taken.push(game.key.clone());
                manual.push(game);
            }
        }
    }
    s.manual_games = manual;

    // Old files may still hold a "ui" section from the removed Input settings
    // tab (controllerTab, controllerButton) or macro-era fields. Those are
    // ignored; every other setting is kept.
    s.tools = crate::tools::normalize_tools(obj.get("tools"));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_has_no_macro_fields() {
        let s = create_default_state();
        let json = serde_json::to_value(&s).unwrap();
        for key in ["macrosEnabled", "presets", "sequences", "controllerBindings", "toggleHotkey"] {
            assert!(json.get(key).is_none(), "default state still has {key}");
        }
        assert_eq!(s.mouse.device_name, DEFAULT_DEVICE_NAME);
        assert_eq!(s.mouse.requested_rate_hz, 1000);
        assert_eq!(s.crosshair.overlay_hotkey, "F8");
        assert!(s.profile_name.is_empty());
        assert!(!s.started);
        assert!(!s.optimize);
        assert!(s.profiles.is_empty());
        assert_eq!(s.tools, crate::tools::ToolsState::default());
    }

    #[test]
    fn empty_or_non_object_input_gives_defaults() {
        assert_eq!(migrate_state(None), create_default_state());
        assert_eq!(migrate_state(Some(&Value::Null)), create_default_state());
        assert_eq!(migrate_state(Some(&serde_json::json!("nope"))), create_default_state());
        assert_eq!(migrate_state(Some(&serde_json::json!({}))), create_default_state());
    }

    #[test]
    fn state_round_trips_through_json() {
        let mut s = create_default_state();
        s.profile_name = "Nyan".to_string();
        s.started = true;
        s.optimize = true;
        s.mouse.requested_rate_hz = 500;
        s.crosshair.enabled = true;
        s.crosshair.selected_id = "ch-plus-green".to_string();
        s.crosshair.overlay_hotkey = "F9".to_string();
        s.set_optimizer_for("rocket-league", {
            let mut g = GameOptimizerSettings::default();
            g.enabled = true;
            g.power_plan = true;
            g
        });
        s.set_optimizer_for("roblox", GameOptimizerSettings::off());
        s.tools.playtime.day = "2026-12-25".to_string();
        s.tools.playtime.today_seconds = 1234.5;
        s.tools.playtime.break_minutes = 45;
        s.tools.aim_game = "valorant".to_string();
        s.tools.aim_dpi = 1600;
        s.tools.aim_sens = 0.35;
        s.tray.close_to_tray = true;
        let raw = serde_json::to_value(&s).unwrap();
        let back = migrate_state(Some(&raw));
        assert_eq!(back, s);
    }

    #[test]
    fn old_macro_state_keeps_everything_else() {
        let old = serde_json::json!({
            "version": 1,
            "profileName": "Old Player",
            "started": true,
            "macrosEnabled": true,
            "optimize": true,
            "toggleHotkey": "F9",
            "presets": [{
                "id": "p-custom", "name": "My edit", "sequenceId": "seq-1",
                "enabled": true, "trigger": { "kind": "mouse", "code": "Mouse4" },
                "playback": "hold", "repeatCount": 50
            }],
            "sequences": [{ "id": "seq-1", "name": "My edit", "actions": [
                { "id": "a1", "type": "key", "key": "G", "down": true },
                { "id": "a2", "type": "delay", "ms": 100000000 }
            ] }],
            "controllerBindings": [{ "id": "cb-1", "button": "y", "sequenceId": "seq-1" }],
            "mouse": { "deviceName": "My Mouse", "requestedRateHz": 500, "rawButtonInput": true, "mode": "macros" },
            "crosshair": { "enabled": true, "selectedId": "ch-dot-white", "overlayHotkey": "F9" },
            "ui": { "selectedPresetId": "p-custom", "bindTab": "switch", "controllerTab": "playstation", "controllerButton": "y" },
            "firstRunTourDone": true
        });
        let s = migrate_state(Some(&old));
        assert_eq!(s.profile_name, "Old Player");
        assert!(s.started);
        assert!(s.optimize);
        assert!(s.first_run_tour_done);
        assert!(s.mouse.device_name == "My Mouse");
        assert_eq!(s.mouse.requested_rate_hz, 500);
        assert_eq!(s.crosshair.overlay_hotkey, "F9");
        let json = serde_json::to_value(&s).unwrap();
        for key in ["macrosEnabled", "presets", "sequences", "controllerBindings", "toggleHotkey"] {
            assert!(json.get(key).is_none(), "migrated state still has {key}");
        }
        // The old Input settings (controller) section is gone, not kept.
        assert!(json.get("ui").is_none(), "migrated state still has ui");
        assert!(json["mouse"].get("mode").is_none());
        // The next load gives the same state: migration is stable.
        assert_eq!(migrate_state(Some(&json)), s);
    }

    #[test]
    fn old_input_settings_load_without_crashing_and_other_settings_stay() {
        let old = serde_json::json!({
            "profileName": "Nyan",
            "theme": { "style": "ocean", "animations": false },
            "tray": { "closeToTray": true, "startMinimized": false },
            "crosshair": { "enabled": true, "selectedId": "ch-dot-green", "overlayHotkey": "F7" },
            "optimizerGames": { "cs2": { "enabled": false, "powerPlan": true } },
            "ui": {
                "controllerTab": "playstation",
                "controllerButton": "y",
                "selectedPresetId": "p-old",
                "bindTab": "switch"
            }
        });
        let s = migrate_state(Some(&old));
        assert_eq!(s.profile_name, "Nyan");
        assert!(s.crosshair.enabled);
        assert_eq!(s.crosshair.overlay_hotkey, "F7");
        assert_eq!(s.theme.style, crate::theme::ThemeStyle::Ocean);
        assert!(!s.theme.animations);
        assert!(s.tray.close_to_tray);
        assert!(!s.optimizer_for("cs2").enabled);
        assert!(s.optimizer_for("cs2").power_plan);
        let json = serde_json::to_value(&s).unwrap();
        assert!(json.get("ui").is_none(), "old Input settings section must be dropped");
        // A saved state with the new tools section round-trips cleanly.
        assert_eq!(migrate_state(Some(&json)), s);
        // A file full of bad Input settings style values still loads.
        let broken = serde_json::json!({
            "ui": { "controllerTab": 5, "controllerButton": ["y"] },
            "profileName": "Ok",
            "optimize": true
        });
        let s = migrate_state(Some(&broken));
        assert_eq!(s.profile_name, "Ok");
        assert!(s.optimize);
        assert!(serde_json::to_value(&s).unwrap().get("ui").is_none());
    }

    #[test]
    fn old_tools_values_are_cleaned_on_load() {
        let old = serde_json::json!({
            "profileName": "Nyan",
            "tools": { "playtime": { "breakMinutes": 7 }, "aimDpi": 99999, "aimGame": "unknown" }
        });
        let s = migrate_state(Some(&old));
        assert_eq!(s.tools.aim_dpi, 800);
        assert_eq!(s.tools.aim_game, "cs2");
        assert_eq!(s.tools.playtime.break_minutes, 0);
        assert_eq!(s.profile_name, "Nyan");
    }

    #[test]
    fn bad_mouse_values_get_safe_defaults() {
        let old = serde_json::json!({ "mouse": { "deviceName": "", "requestedRateHz": 333 } });
        let s = migrate_state(Some(&old));
        assert_eq!(s.mouse.device_name, DEFAULT_DEVICE_NAME);
        assert_eq!(s.mouse.requested_rate_hz, 1000);
    }

    #[test]
    fn legacy_optimizer_sections_migrate_to_the_map() {
        let old = serde_json::json!({
            "optimizer": { "enabled": true, "priority": "above-normal" },
            "rocketLeagueOptimizer": { "enabled": false, "powerPlan": true },
            "optimizerValorant": { "enabled": false }
        });
        let s = migrate_state(Some(&old));
        assert!(s.optimizer_for("fortnite").enabled);
        assert_eq!(s.optimizer_for("fortnite").priority, OptimizerPriority::AboveNormal);
        assert!(!s.optimizer_for("rocket-league").enabled);
        assert!(s.optimizer_for("rocket-league").power_plan);
        assert!(!s.optimizer_for("valorant").enabled);

        // All sections off in an old file: nothing is on, and the default is off.
        let off = serde_json::json!({ "optimizer": { "enabled": false }, "optimizerApex": { "enabled": false } });
        let s = migrate_state(Some(&off));
        assert!(s.optimizer_games.is_empty());
        assert!(!s.optimizer_for("fortnite").enabled);
    }

    #[test]
    fn manual_games_are_cleaned_and_kept() {
        let raw = serde_json::json!({
            "manualGames": [
                { "name": "My Game", "exe": "mygame.exe", "folder": "C:\\Games\\My Game", "key": "my-indie-game" },
                { "name": "", "exe": "", "folder": "" }
            ]
        });
        let s = migrate_state(Some(&raw));
        assert_eq!(s.manual_games.len(), 1);
        assert_eq!(s.manual_games[0].name, "My Game");
        assert_eq!(s.manual_games[0].exe, "mygame.exe");
        assert!(s.manual_games[0].key.starts_with("my-indie-game"));
    }

    #[test]
    fn profile_name_is_trimmed_and_limited() {
        let raw = serde_json::json!({ "profileName": "  Nyan Cat  " });
        assert_eq!(migrate_state(Some(&raw)).profile_name, "Nyan Cat");
        let blank = serde_json::json!({ "profileName": "   " });
        assert!(migrate_state(Some(&blank)).profile_name.is_empty());
        let long = serde_json::json!({ "profileName": "abcdefghijklmnopqrstuvwxyz0123456789" });
        assert_eq!(migrate_state(Some(&long)).profile_name, "abcdefghijklmno");
        assert_eq!(migrate_state(Some(&long)).profile_name.chars().count(), 15);
    }

    #[test]
    fn unknown_game_profile_mappings_are_dropped() {
        let raw = serde_json::json!({
            "profiles": [{ "id": "profile-1", "name": "Mine" }],
            "autoProfiles": false,
            "gameProfiles": { "fortnite": "profile-1", "roblox": "profile-gone", "bad key": "profile-1" }
        });
        let s = migrate_state(Some(&raw));
        assert!(!s.auto_profiles);
        assert_eq!(s.game_profiles.len(), 1);
        assert_eq!(s.game_profiles.get("fortnite").map(String::as_str), Some("profile-1"));
    }
}
