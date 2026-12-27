//! Backup file: export and import all Noraway settings as one JSON file.
//! No account and no server are needed.

use serde_json::{Value, json};

use crate::defaults::migrate_state;
use crate::types::PersistedState;

pub const BACKUP_FORMAT: &str = "noraway-backup";
pub const BACKUP_VERSION: u32 = 1;

/// Every saved setting that travels in a backup file. Runtime values
/// (`started`, crash-recovery records and the last update check time) do not.
const SECTIONS: [&str; 17] = [
    "profileName",
    "mouse",
    "crosshair",
    "optimize",
    "optimizerGames",
    "manualGames",
    "tools",
    "theme",
    "profiles",
    "activeProfileId",
    "defaultProfileId",
    "tray",
    "autoProfiles",
    "gameProfiles",
    "sessionLog",
    "firstRunTourDone",
    "updateCheck",
];

/// Macro sections that old backup files may hold. They are ignored, but a
/// backup that holds only these is still a valid (empty) backup.
const LEGACY_MACRO_SECTIONS: [&str; 3] = ["presets", "sequences", "controllerBindings"];

/// Optimizer sections in old backup files (one per game, before the map).
const LEGACY_OPTIMIZERS: [(&str, &str); 5] = [
    ("optimizer", "fortnite"),
    ("rocketLeagueOptimizer", "rocket-league"),
    ("optimizerValorant", "valorant"),
    ("optimizerCs2", "cs2"),
    ("optimizerApex", "apex"),
];

/// True when a section in a backup has the right JSON form (object, list,
/// text or true/false). A section with the wrong form makes the whole file
/// bad, so a damaged file never resets settings by accident.
fn section_has_valid_form(key: &str, value: &Value) -> bool {
    match key {
        "profileName" | "activeProfileId" | "defaultProfileId" | "updateCheck" => value.is_string(),
        "optimize" | "autoProfiles" | "firstRunTourDone" => value.is_boolean(),
        "manualGames" | "profiles" | "sessionLog" => value.is_array(),
        "mouse" | "crosshair" | "optimizerGames" | "tools" | "theme" | "tray" | "gameProfiles" => {
            value.is_object()
        }
        _ => true,
    }
}

/// Build the text of a backup file from all current settings.
pub fn export_bundle(state: &PersistedState) -> String {
    let mut bundle = serde_json::Map::new();
    bundle.insert("format".to_string(), json!(BACKUP_FORMAT));
    bundle.insert("version".to_string(), json!(BACKUP_VERSION));
    let state_value = serde_json::to_value(state).unwrap_or_else(|_| json!({}));
    if let Some(obj) = state_value.as_object() {
        for key in SECTIONS {
            if let Some(section) = obj.get(key) {
                bundle.insert(key.to_string(), section.clone());
            }
        }
    }
    serde_json::to_string_pretty(&Value::Object(bundle)).unwrap_or_else(|_| "{}".to_string())
}

/// What an import changed, for the message on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportSummary {
    /// Hand-added games that came from the backup (0 when it has none).
    pub manual: usize,
}

/// Read a backup file into the current settings. Every section the file
/// holds is replaced; a section it does not hold (for example in an old
/// backup) keeps the current value. Player name, mouse, Profiles, the Default
/// profile and per-game profile picks, tray, tools, session log and update
/// check all travel, so the same file sets up a new PC. Old macro sections in
/// a backup are ignored. Nothing is changed until the whole file has passed
/// its checks; runtime-only values of this PC stay as they are.
pub fn import_bundle(state: &mut PersistedState, text: &str) -> Result<ImportSummary, String> {
    let value: Value = serde_json::from_str(text).map_err(|_| "The file is not valid JSON.".to_string())?;
    let obj = value
        .as_object()
        .ok_or_else(|| "This file is not a Noraway backup.".to_string())?;
    if obj.get("format").and_then(Value::as_str) != Some(BACKUP_FORMAT) {
        return Err("This file is not a Noraway backup.".to_string());
    }
    let version = obj.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version == 0 || version > BACKUP_VERSION as u64 {
        return Err("This backup was made by a newer Noraway version. Update the app first.".to_string());
    }
    let has_legacy = LEGACY_OPTIMIZERS.iter().any(|(key, _)| obj.contains_key(*key));
    let has_macros = LEGACY_MACRO_SECTIONS.iter().any(|key| obj.contains_key(*key));
    if !SECTIONS.iter().any(|key| obj.contains_key(*key)) && !has_legacy && !has_macros {
        return Err("This backup file has no settings in it.".to_string());
    }
    for key in SECTIONS {
        if let Some(section) = obj.get(key) {
            if !section_has_valid_form(key, section) {
                return Err(format!("The backup file is damaged: the {key} section has the wrong form."));
            }
        }
    }
    let has_manual = obj.contains_key("manualGames");

    let mut merged = serde_json::to_value(&*state).map_err(|_| "Could not read the current settings.".to_string())?;
    {
        let base = merged
            .as_object_mut()
            .ok_or_else(|| "Could not read the current settings.".to_string())?;
        for key in SECTIONS {
            if let Some(section) = obj.get(key) {
                base.insert(key.to_string(), section.clone());
            }
        }
        // Old backups have one optimizer section per game: fold them into the map.
        for (field, game_key) in LEGACY_OPTIMIZERS {
            if let Some(section) = obj.get(field) {
                let map = base
                    .entry("optimizerGames".to_string())
                    .or_insert_with(|| json!({}));
                if let Some(m) = map.as_object_mut() {
                    m.entry(game_key.to_string()).or_insert_with(|| section.clone());
                }
            }
        }
        // Runtime-only values never come from a backup.
        base.remove("optimizerPending");
        base.remove("lastUpdateCheckUnix");
        base.remove("started");
    }
    let clean = migrate_state(Some(&merged));
    // The whole file checked out: now replace the settings that a backup holds.
    state.profile_name = clean.profile_name;
    state.mouse = clean.mouse;
    state.crosshair = clean.crosshair;
    state.optimize = clean.optimize;
    state.optimizer_games = clean.optimizer_games;
    state.manual_games = clean.manual_games;
    state.tools = clean.tools;
    state.theme = clean.theme;
    state.profiles = clean.profiles;
    state.active_profile_id = clean.active_profile_id;
    state.default_profile_id = clean.default_profile_id;
    state.tray = clean.tray;
    state.auto_profiles = clean.auto_profiles;
    state.game_profiles = clean.game_profiles;
    state.session_log = clean.session_log;
    state.first_run_tour_done = clean.first_run_tour_done;
    state.update_check = clean.update_check;
    Ok(ImportSummary {
        manual: if has_manual { state.manual_games.len() } else { 0 },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::{create_default_state, uid};
    use crate::theme::ThemeStyle;

    fn manual_game(key: &str, name: &str, exe: &str, folder: &str) -> crate::games::ManualGame {
        crate::games::ManualGame {
            key: key.to_string(),
            name: name.to_string(),
            exe: exe.to_string(),
            folder: folder.to_string(),
        }
    }

    #[test]
    fn export_then_import_restores_crosshair_theme_and_optimizer() {
        let mut source = create_default_state();
        source.crosshair.enabled = true;
        source.crosshair.selected_id = "ch-plus-green".to_string();
        source.theme.style = ThemeStyle::NeonPurple;
        source.theme.animations = false;
        let mut rocket = crate::types::GameOptimizerSettings::default();
        rocket.power_plan = true;
        source.set_optimizer_for("rocket-league", rocket);
        source.set_optimizer_for("roblox", crate::types::GameOptimizerSettings::off());
        let mut minecraft = crate::types::GameOptimizerSettings::default();
        minecraft.enabled = true;
        source.set_optimizer_for("minecraft", minecraft);
        source.set_optimizer_for("my-indie-game", crate::types::GameOptimizerSettings::off());
        source.manual_games.push(manual_game(
            "my-indie-game",
            "My Indie Game",
            "indie.exe",
            r"C:\Games\Indie",
        ));
        source.profile_name = "Nyan".to_string();
        source.tray.close_to_tray = true;

        let text = export_bundle(&source);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["format"], "noraway-backup");
        assert_eq!(v["version"], 1);
        assert!(v["optimizerGames"]["minecraft"]["enabled"] == true);
        assert!(v["optimizerGames"]["roblox"]["enabled"] == false);
        assert_eq!(v["manualGames"][0]["name"], "My Indie Game");
        assert_eq!(v["manualGames"][0]["exe"], "indie.exe");
        assert_eq!(v["manualGames"][0]["folder"], r"C:\Games\Indie");
        assert_eq!(v["profileName"], "Nyan");
        assert!(v["crosshair"].is_object());
        assert!(v["theme"].is_object());
        // Macro data never goes into a backup.
        for key in ["presets", "sequences", "controllerBindings"] {
            assert!(v.get(key).is_none(), "backup still has {key}");
        }

        let mut target = create_default_state();
        target.profile_name = "Old".to_string();
        target.theme.style = ThemeStyle::Crimson;
        target.crosshair.enabled = false;
        target.tray.close_to_tray = false;

        let summary = import_bundle(&mut target, &text).unwrap();
        assert_eq!(target.crosshair, source.crosshair);
        assert_eq!(target.theme, source.theme);
        assert_eq!(target.optimizer_games, source.optimizer_games);
        assert!(target.optimizer_for("rocket-league").power_plan);
        assert!(!target.optimizer_for("roblox").enabled);
        assert!(!target.optimizer_for("my-indie-game").enabled);
        assert_eq!(summary.manual, 1);
        assert_eq!(target.manual_games, source.manual_games);
        assert_eq!(target.profile_name, source.profile_name);
        assert_eq!(target.tray, source.tray);
    }

    #[test]
    fn full_backup_moves_every_setting_to_a_new_pc() {
        let mut source = create_default_state();
        source.profile_name = "Nyan".to_string();
        source.mouse.device_name = "My Mouse".to_string();
        source.mouse.requested_rate_hz = 500;
        source.crosshair.enabled = true;
        source.crosshair.selected_id = "ch-plus-green".to_string();
        source.crosshair.overlay_hotkey = "F9".to_string();
        source.optimize = true;
        source.theme.style = ThemeStyle::Ocean;
        source.theme.animations = false;
        source.theme.see_through = 0.35;
        source.tools.aim_dpi = 1600;
        source.tools.aim_sens = 0.4;
        source.tools.aim_game = "valorant".to_string();
        source.tray.close_to_tray = true;
        source.tray.start_minimized = true;
        source.auto_profiles = true;
        source.first_run_tour_done = true;
        source.update_check = crate::types::UpdateCheckMode::Weekly;
        let mut rocket = crate::types::GameOptimizerSettings::default();
        rocket.power_plan = true;
        source.set_optimizer_for("rocket-league", rocket);

        // Two profiles: the Default profile for games without one, and a
        // profile picked for Fortnite. Each keeps its own theme.
        let default_id = crate::profiles::save_profile(&mut source, "Everyday");
        source.default_profile_id = default_id.clone();
        source.theme.style = ThemeStyle::Crimson;
        source.crosshair.selected_id = "ch-dot-white".to_string();
        let game_id = crate::profiles::save_profile(&mut source, "Fortnite");
        source.game_profiles.insert("fortnite".into(), game_id.clone());
        source.manual_games.push(manual_game(
            "my-game",
            "My Game",
            "mygame.exe",
            r"C:\Games\My Game",
        ));
        let mut sess = crate::session::GameSession::for_game("fortnite");
        sess.seconds = 120.0;
        source.session_log.push(sess);

        let text = export_bundle(&source);
        let v: Value = serde_json::from_str(&text).unwrap();
        for key in SECTIONS {
            assert!(v.get(key).is_some(), "backup is missing {key}");
        }
        // Runtime-only values stay out of the file.
        assert!(v.get("optimizerPending").is_none());
        assert!(v.get("started").is_none());
        assert!(v.get("lastUpdateCheckUnix").is_none());

        // A fresh PC (default state) gets every setting from the file.
        let mut target = create_default_state();
        target.profile_name = "Old".to_string();
        target.update_check = crate::types::UpdateCheckMode::Off;
        let summary = import_bundle(&mut target, &text).unwrap();
        assert_eq!(summary.manual, 1);
        assert_eq!(target.profile_name, "Nyan");
        assert_eq!(target.mouse, source.mouse);
        assert_eq!(target.crosshair, source.crosshair);
        assert_eq!(target.optimize, source.optimize);
        assert_eq!(target.optimizer_games, source.optimizer_games);
        assert_eq!(target.manual_games, source.manual_games);
        assert_eq!(target.tools, source.tools);
        assert_eq!(target.theme, source.theme);
        assert_eq!(target.profiles, source.profiles);
        assert_eq!(target.profiles.len(), 2);
        assert_eq!(target.profiles[0].theme.as_ref().map(|t| t.style), Some(ThemeStyle::Ocean));
        assert_eq!(target.profiles[1].theme.as_ref().map(|t| t.style), Some(ThemeStyle::Crimson));
        assert_eq!(target.active_profile_id, source.active_profile_id);
        assert_eq!(target.default_profile_id, default_id);
        assert_eq!(target.tray, source.tray);
        assert_eq!(target.auto_profiles, source.auto_profiles);
        assert_eq!(target.game_profiles, source.game_profiles);
        assert_eq!(target.session_log, source.session_log);
        assert!(target.first_run_tour_done);
        assert_eq!(target.update_check, crate::types::UpdateCheckMode::Weekly);
        // Runtime-only values of this PC are kept.
        assert!(!target.started);
        assert!(target.optimizer_pending.is_empty());
    }

    #[test]
    fn old_backup_keeps_settings_it_does_not_hold() {
        let mut state = create_default_state();
        state.profile_name = "Nyan".to_string();
        state.tray.close_to_tray = true;
        let id = crate::profiles::save_profile(&mut state, "Mine");
        state.game_profiles.insert("fortnite".into(), id.clone());
        state.default_profile_id = id.clone();
        let old = json!({ "format": BACKUP_FORMAT, "version": 1, "theme": { "style": "ocean" } }).to_string();
        import_bundle(&mut state, &old).unwrap();
        assert_eq!(state.theme.style, ThemeStyle::Ocean);
        assert_eq!(state.profile_name, "Nyan");
        assert!(state.tray.close_to_tray);
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.game_profiles.get("fortnite").map(String::as_str), Some(id.as_str()));
        assert_eq!(state.default_profile_id, id);
    }

    #[test]
    fn backup_carries_hand_added_games_and_cleans_them() {
        let mut source = create_default_state();
        source.manual_games.push(manual_game(
            "my-game",
            "My Game",
            "mygame.exe",
            r"C:\Games\My Game",
        ));
        source.set_optimizer_for("my-game", crate::types::GameOptimizerSettings::off());

        let text = export_bundle(&source);
        let mut target = create_default_state();
        target.manual_games.push(manual_game("old-game", "Old Game", "old.exe", ""));
        let summary = import_bundle(&mut target, &text).unwrap();
        assert_eq!(summary.manual, 1);
        // The backup's list replaces the old one, and its switch comes back too.
        assert_eq!(target.manual_games, source.manual_games);
        assert!(!target.optimizer_for("my-game").enabled);

        // An old backup without the section keeps the hand-added games on this PC.
        let old = json!({ "format": BACKUP_FORMAT, "version": 1, "theme": { "style": "ocean" } }).to_string();
        let summary = import_bundle(&mut target, &old).unwrap();
        assert_eq!(summary.manual, 0);
        assert_eq!(target.manual_games, source.manual_games);

        // A backup with only hand-added games is not empty; bad entries are
        // dropped and a catalog name gets a free key.
        let edited = json!({
            "format": BACKUP_FORMAT,
            "version": 1,
            "manualGames": [
                { "key": "fortnite", "name": "Fortnite", "exe": "Fortnite.exe", "folder": "" },
                { "name": "", "exe": "x.exe" },
                { "key": "clean-me", "name": "Clean Me", "exe": "C:/Games/Clean/clean.exe", "folder": "C:/Games/Clean/" }
            ],
            "optimizerGames": { "fortnite-2": { "enabled": false } }
        })
        .to_string();
        let summary = import_bundle(&mut target, &edited).unwrap();
        assert_eq!(summary.manual, 2);
        assert_eq!(target.manual_games.len(), 2);
        assert_eq!(target.manual_games[0].key, "fortnite-2");
        assert!(!target.optimizer_for("fortnite-2").enabled);
        assert_eq!(target.manual_games[1].key, "clean-me");
        assert_eq!(target.manual_games[1].exe, "clean.exe");
        assert_eq!(target.manual_games[1].folder, r"C:\Games\Clean");

        // An empty list is still a valid section and clears the old games.
        let empty = json!({ "format": BACKUP_FORMAT, "version": 1, "manualGames": [] }).to_string();
        let summary = import_bundle(&mut target, &empty).unwrap();
        assert_eq!(summary.manual, 0);
        assert!(target.manual_games.is_empty());
    }

    #[test]
    fn bad_files_give_clear_errors_and_leave_settings_alone() {
        let mut state = create_default_state();
        state.theme.style = ThemeStyle::Ocean;
        state.profile_name = "Nyan".to_string();
        let id = crate::profiles::save_profile(&mut state, "Mine");
        state.default_profile_id = id;
        let before = state.clone();

        assert_eq!(import_bundle(&mut state, "{ not json").unwrap_err(), "The file is not valid JSON.");
        assert_eq!(import_bundle(&mut state, "[1,2]").unwrap_err(), "This file is not a Noraway backup.");
        assert_eq!(import_bundle(&mut state, "{\"format\":\"other\"}").unwrap_err(), "This file is not a Noraway backup.");
        let newer = json!({ "format": BACKUP_FORMAT, "version": 99, "theme": {} }).to_string();
        assert!(import_bundle(&mut state, &newer).unwrap_err().contains("newer Noraway version"));
        let empty = json!({ "format": BACKUP_FORMAT, "version": 1 }).to_string();
        assert_eq!(import_bundle(&mut state, &empty).unwrap_err(), "This backup file has no settings in it.");
        // Sections with the wrong form are refused as a whole: nothing is reset.
        let damaged = json!({
            "format": BACKUP_FORMAT,
            "version": 1,
            "theme": "not an object",
            "crosshair": { "enabled": true }
        })
        .to_string();
        assert!(import_bundle(&mut state, &damaged).unwrap_err().contains("damaged"));
        let damaged_profiles = json!({
            "format": BACKUP_FORMAT,
            "version": 1,
            "profileName": "Other",
            "profiles": "not a list"
        })
        .to_string();
        assert!(import_bundle(&mut state, &damaged_profiles).unwrap_err().contains("damaged"));
        assert_eq!(state, before);
    }

    #[test]
    fn old_macro_backups_import_safely_and_are_ignored() {
        let text = json!({
            "format": BACKUP_FORMAT,
            "version": 1,
            "theme": { "style": "neon-purple", "animations": "yes", "custom": { "bg": "#ABC" } },
            "crosshair": { "enabled": true, "selectedId": "ch-plus-green", "custom": { "dotSize": 999 } },
            "presets": [{
                "id": "p-custom", "name": "Hand made", "sequenceId": "seq-1",
                "trigger": { "kind": "key", "code": "S" }, "buttonHoldMs": 99999
            }],
            "sequences": [{ "id": "seq-1", "name": "Hand made", "actions": [
                { "id": "a1", "type": "delay", "ms": 99999999 }
            ] }],
            "controllerBindings": [{ "id": "cb-1", "button": "y", "sequenceId": "seq-1" }]
        })
        .to_string();
        let mut state = create_default_state();
        let summary = import_bundle(&mut state, &text).unwrap();
        assert_eq!(summary.manual, 0);
        assert_eq!(state.theme.style, ThemeStyle::NeonPurple);
        assert!(state.theme.animations);
        assert_eq!(state.theme.custom.bg, "#aabbcc");
        assert!(state.crosshair.enabled);
        assert_eq!(state.crosshair.custom.dot_size, 20.0);
        let saved = serde_json::to_value(&state).unwrap();
        for key in ["presets", "sequences", "controllerBindings"] {
            assert!(saved.get(key).is_none(), "imported state still has {key}");
        }

        // A backup that only holds macro data is accepted as an empty backup.
        let only_macros = json!({
            "format": BACKUP_FORMAT, "version": 1,
            "presets": [{ "id": "p-1", "name": "One", "sequenceId": "seq-1" }],
            "sequences": []
        })
        .to_string();
        let before = state.clone();
        import_bundle(&mut state, &only_macros).unwrap();
        assert_eq!(state, before);
    }

    #[test]
    fn old_backups_with_one_section_per_game_still_import() {
        let text = json!({
            "format": BACKUP_FORMAT,
            "version": 1,
            "optimizer": { "enabled": true },
            "rocketLeagueOptimizer": { "enabled": false, "powerPlan": true },
            "optimizerValorant": { "enabled": false, "priority": "above-normal" }
        })
        .to_string();
        let mut state = create_default_state();
        import_bundle(&mut state, &text).unwrap();
        assert!(state.optimizer_for("fortnite").enabled);
        assert!(!state.optimizer_for("rocket-league").enabled);
        assert!(state.optimizer_for("rocket-league").power_plan);
        assert!(!state.optimizer_for("valorant").enabled);
        assert_eq!(state.optimizer_for("valorant").priority, crate::types::OptimizerPriority::AboveNormal);
        // A game that was not in the backup keeps the default (off).
        assert!(!state.optimizer_for("cs2").enabled);
    }

    #[test]
    fn import_restores_profiles_and_the_active_profile() {
        let mut state = create_default_state();
        let id = crate::profiles::save_profile(&mut state, "Fortnite");
        state.active_profile_id = id.clone();
        state.default_profile_id = id.clone();
        let text = export_bundle(&state);
        let mut other = create_default_state();
        import_bundle(&mut other, &text).unwrap();
        assert_eq!(other.profiles.len(), 1);
        assert_eq!(other.active_profile_id, id);
        assert_eq!(other.default_profile_id, id);
        let _ = uid("t");
    }
}
