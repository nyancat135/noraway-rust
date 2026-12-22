//! Backup file: export and import macros, crosshair, theme and optimizer
//! settings as one JSON file. No account and no server are needed.

use serde_json::{Value, json};

use crate::presets::migrate_state;
use crate::types::PersistedState;

pub const BACKUP_FORMAT: &str = "noraway-backup";
pub const BACKUP_VERSION: u32 = 1;

/// Names of the state sections that travel in a backup file.
const SECTIONS: [&str; 11] = [
    "presets",
    "sequences",
    "controllerBindings",
    "crosshair",
    "optimize",
    "optimizer",
    "rocketLeagueOptimizer",
    "optimizerValorant",
    "optimizerCs2",
    "optimizerApex",
    "theme",
];

/// Build the text of a backup file from the current settings.
pub fn export_bundle(state: &PersistedState) -> String {
    let bundle = json!({
        "format": BACKUP_FORMAT,
        "version": BACKUP_VERSION,
        "presets": state.presets,
        "sequences": state.sequences,
        "controllerBindings": state.controller_bindings,
        "crosshair": state.crosshair,
        "optimize": state.optimize,
        "optimizer": state.optimizer,
        "rocketLeagueOptimizer": state.rocket_league_optimizer,
        "optimizerValorant": state.optimizer_valorant,
        "optimizerCs2": state.optimizer_cs2,
        "optimizerApex": state.optimizer_apex,
        "theme": state.theme,
    });
    serde_json::to_string_pretty(&bundle).unwrap_or_else(|_| "{}".to_string())
}

/// What an import changed, for the message on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportSummary {
    pub presets: usize,
    pub sequences: usize,
    pub bindings: usize,
}

/// Read a backup file into the current settings. Macros, crosshair, theme and
/// optimizer settings are replaced; the player name, profiles, mouse and tray
/// settings stay as they are. Every value is cleaned the same way as the state
/// file, so a hand-edited or old backup file cannot break the app.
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
    if !SECTIONS.iter().any(|key| obj.contains_key(*key)) {
        return Err("This backup file has no settings in it.".to_string());
    }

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
        // Profiles are a separate part of the state file, not part of a backup.
        base.remove("profiles");
        base.remove("activeProfileId");
    }
    let clean = migrate_state(Some(&merged));
    state.presets = clean.presets;
    state.sequences = clean.sequences;
    state.controller_bindings = clean.controller_bindings;
    state.crosshair = clean.crosshair;
    state.optimize = clean.optimize;
    state.optimizer = clean.optimizer;
    state.rocket_league_optimizer = clean.rocket_league_optimizer;
    state.optimizer_valorant = clean.optimizer_valorant;
    state.optimizer_cs2 = clean.optimizer_cs2;
    state.optimizer_apex = clean.optimizer_apex;
    state.theme = clean.theme;
    if !state.presets.iter().any(|p| p.id == state.ui.selected_preset_id) {
        state.ui.selected_preset_id = state.presets.first().map(|p| p.id.clone()).unwrap_or_default();
    }
    state.active_profile_id.clear();
    Ok(ImportSummary {
        presets: state.presets.len(),
        sequences: state.sequences.len(),
        bindings: state.controller_bindings.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::create_default_state;
    use crate::theme::ThemeStyle;
    use crate::types::PlaybackMode;

    #[test]
    fn export_then_import_restores_macros_crosshair_theme_and_optimizer() {
        let mut source = create_default_state();
        source.presets.truncate(2);
        source.presets[0].name = "My edit".to_string();
        source.presets[0].playback = PlaybackMode::Toggle;
        source.sequences.truncate(2);
        source.crosshair.enabled = true;
        source.crosshair.selected_id = "ch-plus-green".to_string();
        source.theme.style = ThemeStyle::NeonPurple;
        source.theme.animations = false;
        source.optimizer.enabled = true;
        source.rocket_league_optimizer.enabled = true;
        source.rocket_league_optimizer.power_plan = true;
        source.optimizer_valorant.enabled = true;
        source.optimizer_cs2.enabled = true;
        source.optimizer_apex.enabled = true;

        let text = export_bundle(&source);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["format"], "noraway-backup");
        assert_eq!(v["version"], 1);

        let mut target = create_default_state();
        target.profile_name = "Nyan".to_string();
        target.theme.style = ThemeStyle::Crimson;
        target.crosshair.enabled = false;
        target.tray.close_to_tray = true;

        let summary = import_bundle(&mut target, &text).unwrap();
        assert_eq!(summary.presets, 2);
        assert_eq!(summary.sequences, 2);
        assert_eq!(target.presets, source.presets);
        assert_eq!(target.sequences, source.sequences);
        assert_eq!(target.crosshair, source.crosshair);
        assert_eq!(target.theme, source.theme);
        assert_eq!(target.optimizer, source.optimizer);
        assert_eq!(target.rocket_league_optimizer, source.rocket_league_optimizer);
        assert_eq!(target.optimizer_valorant, source.optimizer_valorant);
        assert_eq!(target.optimizer_cs2, source.optimizer_cs2);
        assert_eq!(target.optimizer_apex, source.optimizer_apex);
        // Things outside a backup stay as they were.
        assert_eq!(target.profile_name, "Nyan");
        assert!(target.tray.close_to_tray);
        assert_eq!(target.ui.selected_preset_id, source.presets[0].id);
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
    fn hand_edited_backup_values_are_cleaned() {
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
            ] }]
        })
        .to_string();
        let mut state = create_default_state();
        let summary = import_bundle(&mut state, &text).unwrap();
        assert_eq!(summary.presets, 1);
        assert_eq!(state.presets[0].name, "Hand made");
        assert!(state.presets[0].button_hold_ms <= 500);
        assert_eq!(state.theme.style, ThemeStyle::NeonPurple);
        assert!(state.theme.animations);
        assert_eq!(state.theme.custom.bg, "#aabbcc");
        assert!(state.crosshair.enabled);
        assert_eq!(state.crosshair.custom.dot_size, 20.0);
        assert_eq!(state.sequences[0].actions.len(), 1);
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
    }
}
