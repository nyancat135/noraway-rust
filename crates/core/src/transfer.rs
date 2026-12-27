//! Backup file: export and import crosshair, theme, optimizer settings
//! and hand-added games as one JSON file. No account and no server are needed.

use serde_json::{Value, json};

use crate::defaults::migrate_state;
use crate::types::PersistedState;

pub const BACKUP_FORMAT: &str = "noraway-backup";
pub const BACKUP_VERSION: u32 = 1;

/// Names of the state sections that travel in a backup file.
const SECTIONS: [&str; 5] = [
    "crosshair",
    "optimize",
    "optimizerGames",
    "manualGames",
    "theme",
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

/// Build the text of a backup file from the current settings.
pub fn export_bundle(state: &PersistedState) -> String {
    let bundle = json!({
        "format": BACKUP_FORMAT,
        "version": BACKUP_VERSION,
        "crosshair": state.crosshair,
        "optimize": state.optimize,
        "optimizerGames": state.optimizer_games,
        "manualGames": state.manual_games,
        "theme": state.theme,
    });
    serde_json::to_string_pretty(&bundle).unwrap_or_else(|_| "{}".to_string())
}

/// What an import changed, for the message on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportSummary {
    /// Hand-added games that came from the backup (0 when it has none).
    pub manual: usize,
}

/// Read a backup file into the current settings. Crosshair, theme, optimizer
/// settings and hand-added games are replaced; the player name, profiles,
/// mouse and tray settings stay as they are. An old backup without hand-added
/// games keeps the ones added on this PC. Old macro sections in a backup are
/// ignored. Every value is cleaned the same way as the state file, so a
/// hand-edited or old backup file cannot break the app.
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
        // Profiles are a separate part of the state file, not part of a backup.
        base.remove("profiles");
        base.remove("activeProfileId");
    }
    let clean = migrate_state(Some(&merged));
    state.crosshair = clean.crosshair;
    state.optimize = clean.optimize;
    state.optimizer_games = clean.optimizer_games;
    state.manual_games = clean.manual_games;
    state.theme = clean.theme;
    state.active_profile_id.clear();
    Ok(ImportSummary {
        manual: if has_manual { state.manual_games.len() } else { 0 },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::{create_default_state, uid};
    use crate::theme::ThemeStyle;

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
        source.manual_games.push(crate::games::ManualGame {
            key: "my-indie-game".to_string(),
            name: "My Indie Game".to_string(),
            exe: "indie.exe".to_string(),
            folder: r"C:\Games\Indie".to_string(),
        });

        let text = export_bundle(&source);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["format"], "noraway-backup");
        assert_eq!(v["version"], 1);
        assert!(v["optimizerGames"]["minecraft"]["enabled"] == true);
        assert!(v["optimizerGames"]["roblox"]["enabled"] == false);
        assert_eq!(v["manualGames"][0]["name"], "My Indie Game");
        assert_eq!(v["manualGames"][0]["exe"], "indie.exe");
        assert_eq!(v["manualGames"][0]["folder"], r"C:\Games\Indie");
        // Macro data never goes into a backup.
        for key in ["presets", "sequences", "controllerBindings"] {
            assert!(v.get(key).is_none(), "backup still has {key}");
        }

        let mut target = create_default_state();
        target.profile_name = "Nyan".to_string();
        target.theme.style = ThemeStyle::Crimson;
        target.crosshair.enabled = false;
        target.tray.close_to_tray = true;

        let summary = import_bundle(&mut target, &text).unwrap();
        assert_eq!(target.crosshair, source.crosshair);
        assert_eq!(target.theme, source.theme);
        assert_eq!(target.optimizer_games, source.optimizer_games);
        assert!(target.optimizer_for("rocket-league").power_plan);
        assert!(!target.optimizer_for("roblox").enabled);
        assert!(!target.optimizer_for("my-indie-game").enabled);
        assert_eq!(summary.manual, 1);
        assert_eq!(target.manual_games, source.manual_games);
        // Things outside a backup stay as they were.
        assert_eq!(target.profile_name, "Nyan");
        assert!(target.tray.close_to_tray);
    }

    #[test]
    fn backup_carries_hand_added_games_and_cleans_them() {
        let mut source = create_default_state();
        source.manual_games.push(crate::games::ManualGame {
            key: "my-game".to_string(),
            name: "My Game".to_string(),
            exe: "mygame.exe".to_string(),
            folder: r"C:\Games\My Game".to_string(),
        });
        source.set_optimizer_for("my-game", crate::types::GameOptimizerSettings::off());

        let text = export_bundle(&source);
        let mut target = create_default_state();
        target.manual_games.push(crate::games::ManualGame {
            key: "old-game".to_string(),
            name: "Old Game".to_string(),
            exe: "old.exe".to_string(),
            folder: String::new(),
        });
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
        let before = state.clone();

        assert_eq!(import_bundle(&mut state, "{ not json").unwrap_err(), "The file is not valid JSON.");
        assert_eq!(import_bundle(&mut state, "[1,2]").unwrap_err(), "This file is not a Noraway backup.");
        assert_eq!(import_bundle(&mut state, "{\"format\":\"other\"}").unwrap_err(), "This file is not a Noraway backup.");
        let newer = json!({ "format": BACKUP_FORMAT, "version": 99, "theme": {} }).to_string();
        assert!(import_bundle(&mut state, &newer).unwrap_err().contains("newer Noraway version"));
        let empty = json!({ "format": BACKUP_FORMAT, "version": 1 }).to_string();
        assert_eq!(import_bundle(&mut state, &empty).unwrap_err(), "This backup file has no settings in it.");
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
    fn import_clears_the_active_profile_marker() {
        let mut state = create_default_state();
        let id = crate::profiles::save_profile(&mut state, "Fortnite");
        state.active_profile_id = id;
        let text = export_bundle(&state);
        import_bundle(&mut state, &text).unwrap();
        assert!(state.active_profile_id.is_empty());
        assert_eq!(state.profiles.len(), 1);
        let _ = uid("t");
    }
}
