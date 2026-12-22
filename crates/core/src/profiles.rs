//! Named game profiles. A profile is a saved set of macros, controller
//! bindings, crosshair and optimizer switches. One click loads it, so each
//! game can keep its own setup.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::presets::uid;
use crate::types::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub presets: Vec<Preset>,
    #[serde(default)]
    pub sequences: Vec<Sequence>,
    #[serde(default)]
    pub controller_bindings: Vec<ControllerBinding>,
    pub crosshair: CrosshairState,
    #[serde(default)]
    pub optimizer: FortniteOptimizerSettings,
    #[serde(default)]
    pub rocket_league_optimizer: RocketLeagueOptimizerSettings,
    #[serde(default)]
    pub optimizer_valorant: FortniteOptimizerSettings,
    #[serde(default)]
    pub optimizer_cs2: FortniteOptimizerSettings,
    #[serde(default)]
    pub optimizer_apex: FortniteOptimizerSettings,
}

fn clean_name(name: &str) -> String {
    let trimmed = name.trim();
    let short: String = trimmed.chars().take(32).collect();
    if short.is_empty() {
        "Profile".to_string()
    } else {
        short
    }
}

impl Profile {
    /// Take a snapshot of the current settings under the given name.
    pub fn from_state(state: &PersistedState, name: &str) -> Self {
        Self {
            id: uid("profile"),
            name: clean_name(name),
            presets: state.presets.clone(),
            sequences: state.sequences.clone(),
            controller_bindings: state.controller_bindings.clone(),
            crosshair: state.crosshair.clone(),
            optimizer: state.optimizer.clone(),
            rocket_league_optimizer: state.rocket_league_optimizer.clone(),
            optimizer_valorant: state.optimizer_valorant.clone(),
            optimizer_cs2: state.optimizer_cs2.clone(),
            optimizer_apex: state.optimizer_apex.clone(),
        }
    }

    /// Put this profile's settings into the live state and mark it active.
    pub fn apply(&self, state: &mut PersistedState) {
        state.presets = self.presets.clone();
        state.sequences = self.sequences.clone();
        state.controller_bindings = self.controller_bindings.clone();
        state.crosshair = self.crosshair.clone();
        state.optimizer = self.optimizer.clone();
        state.rocket_league_optimizer = self.rocket_league_optimizer.clone();
        state.optimizer_valorant = self.optimizer_valorant.clone();
        state.optimizer_cs2 = self.optimizer_cs2.clone();
        state.optimizer_apex = self.optimizer_apex.clone();
        if !state.presets.iter().any(|p| p.id == state.ui.selected_preset_id) {
            state.ui.selected_preset_id = state.presets.first().map(|p| p.id.clone()).unwrap_or_default();
        }
        state.active_profile_id = self.id.clone();
    }
}

/// Save the current settings as a named profile. A profile with the same name
/// (ignoring case) is overwritten and keeps its id. Returns the profile id.
pub fn save_profile(state: &mut PersistedState, name: &str) -> String {
    let name = clean_name(name);
    if let Some(pos) = state.profiles.iter().position(|p| p.name.eq_ignore_ascii_case(&name)) {
        let id = state.profiles[pos].id.clone();
        let mut fresh = Profile::from_state(state, &name);
        fresh.id = id.clone();
        state.profiles[pos] = fresh;
        state.active_profile_id = id.clone();
        return id;
    }
    let fresh = Profile::from_state(state, &name);
    let id = fresh.id.clone();
    state.profiles.push(fresh);
    state.active_profile_id = id.clone();
    id
}

/// Load a profile by id. Returns false when the id is not known.
pub fn load_profile(state: &mut PersistedState, id: &str) -> bool {
    match state.profiles.iter().find(|p| p.id == id).cloned() {
        Some(profile) => {
            profile.apply(state);
            true
        }
        None => false,
    }
}

/// Delete a profile by id. Returns false when the id is not known.
pub fn delete_profile(state: &mut PersistedState, id: &str) -> bool {
    let before = state.profiles.len();
    state.profiles.retain(|p| p.id != id);
    if state.profiles.len() == before {
        return false;
    }
    if state.active_profile_id == id {
        state.active_profile_id.clear();
    }
    true
}

/// Name of the active profile, when one is loaded or saved.
pub fn active_profile_name(state: &PersistedState) -> Option<&str> {
    state
        .profiles
        .iter()
        .find(|p| p.id == state.active_profile_id)
        .map(|p| p.name.as_str())
}

/// Short line for the profile list: preset count and optimizer switches.
pub fn profile_summary(profile: &Profile) -> String {
    let mut parts = vec![format!("{} presets", profile.presets.len())];
    if profile.optimizer.enabled {
        parts.push("Fortnite optimizer on".to_string());
    }
    if profile.rocket_league_optimizer.enabled {
        parts.push("Rocket League optimizer on".to_string());
    }
    if profile.optimizer_valorant.enabled {
        parts.push("Valorant optimizer on".to_string());
    }
    if profile.optimizer_cs2.enabled {
        parts.push("CS2 optimizer on".to_string());
    }
    if profile.optimizer_apex.enabled {
        parts.push("Apex optimizer on".to_string());
    }
    if profile.crosshair.enabled {
        parts.push("crosshair on".to_string());
    }
    parts.join(" · ")
}

/// Read one saved profile from JSON. Bad profile entries are dropped.
pub fn migrate_profile(value: &Value) -> Option<Profile> {
    let obj = value.as_object()?;
    let id = obj.get("id")?.as_str()?.to_string();
    if id.is_empty() {
        return None;
    }
    let name = clean_name(obj.get("name").and_then(Value::as_str).unwrap_or("Profile"));
    // The profile body uses the same field names as the state file, so the
    // normal state migration cleans and clamps every value.
    let mut copy = obj.clone();
    for key in ["id", "name", "profiles", "activeProfileId", "tray", "ui", "profileName"] {
        copy.remove(key);
    }
    let state = crate::presets::migrate_state(Some(&Value::Object(copy)));
    Some(Profile {
        id,
        name,
        presets: state.presets,
        sequences: state.sequences,
        controller_bindings: state.controller_bindings,
        crosshair: state.crosshair,
        optimizer: state.optimizer,
        rocket_league_optimizer: state.rocket_league_optimizer,
        optimizer_valorant: state.optimizer_valorant,
        optimizer_cs2: state.optimizer_cs2,
        optimizer_apex: state.optimizer_apex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::{create_default_state, migrate_state};

    fn state_with_profiles() -> PersistedState {
        let mut s = create_default_state();
        s.crosshair.enabled = true;
        s.crosshair.selected_id = "ch-plus-green".to_string();
        s.optimizer.enabled = true;
        s.tray.close_to_tray = true;
        s
    }

    #[test]
    fn save_then_change_then_load_restores_everything() {
        let mut s = state_with_profiles();
        let id = save_profile(&mut s, "Fortnite");
        assert_eq!(active_profile_name(&s), Some("Fortnite"));
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].crosshair.selected_id, "ch-plus-green");
        assert!(s.profiles[0].optimizer.enabled);

        // Change the live settings.
        s.crosshair.enabled = false;
        s.crosshair.selected_id = "ch-dot-white".to_string();
        s.optimizer.enabled = false;
        s.presets.truncate(2);
        s.rocket_league_optimizer.enabled = true;

        assert!(load_profile(&mut s, &id));
        assert!(s.crosshair.enabled);
        assert_eq!(s.crosshair.selected_id, "ch-plus-green");
        assert!(s.optimizer.enabled);
        assert!(!s.rocket_league_optimizer.enabled);
        assert_eq!(s.presets.len(), 9);
        assert_eq!(s.ui.selected_preset_id, "p-double-edit");
        assert_eq!(active_profile_name(&s), Some("Fortnite"));
    }

    #[test]
    fn same_name_overwrites_and_other_names_add() {
        let mut s = state_with_profiles();
        let first = save_profile(&mut s, "Fortnite");
        s.crosshair.enabled = false;
        let again = save_profile(&mut s, "  fortnite  ");
        assert_eq!(first, again);
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].name, "fortnite");
        assert!(!s.profiles[0].crosshair.enabled);

        assert_eq!(profile_summary(&s.profiles[0]), "9 presets · Fortnite optimizer on");
        s.optimizer.enabled = false;
        let _rocket = save_profile(&mut s, "Rocket League");
        assert_eq!(s.profiles.len(), 2);
        assert_eq!(active_profile_name(&s), Some("Rocket League"));
        assert_eq!(profile_summary(&s.profiles[1]), "9 presets");
    }

    #[test]
    fn empty_name_gets_a_default() {
        let mut s = create_default_state();
        let id = save_profile(&mut s, "   ");
        assert_eq!(s.profiles[0].name, "Profile");
        assert!(!id.is_empty());
    }

    #[test]
    fn delete_clears_the_active_marker_only_for_that_profile() {
        let mut s = create_default_state();
        let a = save_profile(&mut s, "A");
        let b = save_profile(&mut s, "B");
        assert!(delete_profile(&mut s, &b));
        assert_eq!(s.profiles.len(), 1);
        assert!(s.active_profile_id.is_empty());
        assert!(load_profile(&mut s, &a));
        assert!(!delete_profile(&mut s, "missing"));
        assert!(!load_profile(&mut s, "missing"));
        assert_eq!(s.profiles[0].id, a);
    }

    #[test]
    fn loading_a_profile_keeps_or_fixes_the_selected_preset() {
        let mut s = create_default_state();
        let id = save_profile(&mut s, "Mine");
        s.ui.selected_preset_id = "p-pick-up".to_string();
        assert!(load_profile(&mut s, &id));
        // That preset is part of the profile, so the selection stays.
        assert_eq!(s.ui.selected_preset_id, "p-pick-up");

        // A profile without the selected preset falls back to its first preset.
        s.presets.truncate(2);
        let small = save_profile(&mut s, "Small");
        s.ui.selected_preset_id = "p-pick-up".to_string();
        assert!(load_profile(&mut s, &small));
        assert_eq!(s.presets.len(), 2);
        assert_eq!(s.ui.selected_preset_id, s.presets[0].id);
    }

    #[test]
    fn profiles_round_trip_through_the_state_file() {
        let mut s = state_with_profiles();
        save_profile(&mut s, "Fortnite");
        s.tray.start_minimized = true;
        s.tray.start_with_windows = false;
        let raw = serde_json::to_value(&s).unwrap();
        let back = migrate_state(Some(&raw));
        assert_eq!(back.profiles, s.profiles);
        assert_eq!(back.active_profile_id, s.active_profile_id);
        assert_eq!(back.tray, s.tray);
        assert!(back.tray.close_to_tray);
        assert!(back.tray.start_minimized);
    }

    #[test]
    fn profiles_keep_the_newer_game_optimizer_switches() {
        let mut s = create_default_state();
        s.optimizer_valorant.enabled = true;
        let id = save_profile(&mut s, "Valorant");
        assert!(s.profiles[0].optimizer_valorant.enabled);
        assert_eq!(profile_summary(&s.profiles[0]), "9 presets · Valorant optimizer on");
        s.optimizer_valorant.enabled = false;
        s.optimizer_cs2.enabled = true;
        assert!(load_profile(&mut s, &id));
        assert!(s.optimizer_valorant.enabled);
        assert!(!s.optimizer_cs2.enabled);
    }

    #[test]
    fn old_state_files_get_empty_profiles_and_default_tray() {
        let raw = serde_json::json!({ "profileName": "Nyan" });
        let s = migrate_state(Some(&raw));
        assert!(s.profiles.is_empty());
        assert!(s.active_profile_id.is_empty());
        assert_eq!(s.tray, TraySettings::default());
    }

    #[test]
    fn broken_profile_entries_are_dropped_and_bad_active_id_is_cleared() {
        let raw = serde_json::json!({
            "activeProfileId": "profile-gone",
            "profiles": [
                { "name": "No id" },
                { "id": "profile-1", "name": "Good", "presets": [{
                    "id": "p-custom", "name": "My edit", "sequenceId": "seq-1", "trigger": { "kind": "key", "code": "S" }
                }], "sequences": [{ "id": "seq-1", "name": "My edit", "actions": [
                    { "id": "a1", "type": "key", "key": "G", "down": true }
                ] }] }
            ]
        });
        let s = migrate_state(Some(&raw));
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].id, "profile-1");
        assert_eq!(s.profiles[0].presets.len(), 1);
        assert_eq!(s.profiles[0].sequences.len(), 1);
        assert!(s.active_profile_id.is_empty());
    }
}
