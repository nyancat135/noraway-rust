//! Named game profiles. A profile is a saved set of crosshair, theme and
//! optimizer settings. One click loads it, so each game can keep its own setup.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::defaults::uid;
use crate::games;
use crate::theme::ThemeState;
use crate::types::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub crosshair: CrosshairState,
    /// UI colour style saved with the profile. Older profiles have none and
    /// leave the current theme alone when loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeState>,
    /// Optimizer switches per game key. Games without an entry use the default (off).
    #[serde(default)]
    pub optimizers: BTreeMap<String, GameOptimizerSettings>,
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

/// The part of the live state a profile holds: crosshair, theme and optimizer
/// switches. Used for saved profiles and for the snapshot that auto game
/// profiles put back after a game closes.
#[derive(Clone, Debug, PartialEq)]
pub struct GameSetup {
    pub crosshair: CrosshairState,
    pub theme: Option<ThemeState>,
    pub optimizers: BTreeMap<String, GameOptimizerSettings>,
}

impl GameSetup {
    /// Snapshot the current live settings.
    pub fn capture(state: &PersistedState) -> Self {
        Self {
            crosshair: state.crosshair.clone(),
            theme: Some(state.theme.clone()),
            optimizers: state.optimizer_games.clone(),
        }
    }

    /// Put these settings into the live state. Does not change the active profile id.
    pub fn apply(&self, state: &mut PersistedState) {
        state.crosshair = self.crosshair.clone();
        if let Some(theme) = &self.theme {
            state.theme = theme.clone();
        }
        state.optimizer_games = self.optimizers.clone();
    }
}

impl Profile {
    /// Take a snapshot of the current settings under the given name.
    pub fn from_state(state: &PersistedState, name: &str) -> Self {
        let s = GameSetup::capture(state);
        Self {
            id: uid("profile"),
            name: clean_name(name),
            crosshair: s.crosshair,
            theme: s.theme,
            optimizers: s.optimizers,
        }
    }

    /// The settings this profile holds, in the shape auto game profiles use.
    pub fn setup(&self) -> GameSetup {
        GameSetup {
            crosshair: self.crosshair.clone(),
            theme: self.theme.clone(),
            optimizers: self.optimizers.clone(),
        }
    }

    /// Put this profile's settings into the live state and mark it active.
    pub fn apply(&self, state: &mut PersistedState) {
        self.setup().apply(state);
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
    // The Default profile marker goes with the profile.
    if state.default_profile_id == id {
        state.default_profile_id.clear();
    }
    // A game mapped to this profile goes back to "not mapped".
    state.game_profiles.retain(|_, pid| pid != id);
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

/// Short line for the profile list: optimizer switches and crosshair state.
pub fn profile_summary(profile: &Profile) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut on: Vec<&str> = profile
        .optimizers
        .iter()
        .filter(|(_, g)| g.enabled)
        .map(|(key, _)| key.as_str())
        .collect();
    on.sort_by_key(|key| {
        games::CATALOG
            .iter()
            .position(|g| g.key == *key)
            .unwrap_or(usize::MAX)
    });
    for key in on.iter().take(2) {
        parts.push(format!("{} optimizer on", games::name_for(key)));
    }
    if on.len() > 2 {
        parts.push(format!("+{} more on", on.len() - 2));
    }
    if profile.crosshair.enabled {
        parts.push("crosshair on".to_string());
    } else {
        parts.push("crosshair off".to_string());
    }
    if let Some(theme) = &profile.theme {
        parts.push(format!("theme {}", theme.style_name()));
    }
    parts.join(" · ")
}

/// Read one saved profile from JSON. Bad profile entries are dropped.
/// Macro-era fields in old profiles (presets, sequences, controller bindings)
/// are ignored.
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
    // A saved profile keeps its optimizer map as "optimizers"; the state file
    // calls the same data "optimizerGames".
    if let Some(v) = copy.remove("optimizers") {
        copy.insert("optimizerGames".to_string(), v);
    }
    let has_theme = copy.contains_key("theme");
    let state = crate::defaults::migrate_state(Some(&Value::Object(copy)));
    Some(Profile {
        id,
        name,
        crosshair: state.crosshair,
        // Only profiles that saved a theme change the theme when loaded.
        theme: if has_theme { Some(state.theme) } else { None },
        optimizers: state.optimizer_games,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::{create_default_state, migrate_state};

    fn on() -> GameOptimizerSettings {
        let mut g = GameOptimizerSettings::default();
        g.enabled = true;
        g
    }

    fn state_with_profiles() -> PersistedState {
        let mut s = create_default_state();
        s.crosshair.enabled = true;
        s.crosshair.selected_id = "ch-plus-green".to_string();
        s.set_optimizer_for("fortnite", on());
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
        assert!(s.profiles[0].optimizers.get("fortnite").unwrap().enabled);

        // Change the live settings.
        s.crosshair.enabled = false;
        s.crosshair.selected_id = "ch-dot-white".to_string();
        s.set_optimizer_for("fortnite", GameOptimizerSettings::off());
        s.set_optimizer_for("minecraft", GameOptimizerSettings::off());

        assert!(load_profile(&mut s, &id));
        assert!(s.crosshair.enabled);
        assert_eq!(s.crosshair.selected_id, "ch-plus-green");
        assert!(s.optimizer_for("fortnite").enabled);
        // A game that was not in the profile goes back to the default (off).
        assert!(!s.optimizer_for("minecraft").enabled);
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

        assert_eq!(profile_summary(&s.profiles[0]), "Fortnite optimizer on · crosshair off · theme Noraway dark");
        s.set_optimizer_for("fortnite", GameOptimizerSettings::off());
        let _rocket = save_profile(&mut s, "Rocket League");
        assert_eq!(s.profiles.len(), 2);
        assert_eq!(active_profile_name(&s), Some("Rocket League"));
        assert_eq!(profile_summary(&s.profiles[1]), "crosshair off · theme Noraway dark");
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
        s.set_optimizer_for("valorant", GameOptimizerSettings::off());
        s.set_optimizer_for("cs2", GameOptimizerSettings::off());
        let id = save_profile(&mut s, "Valorant");
        assert!(!s.profiles[0].optimizers.get("valorant").unwrap().enabled);
        assert_eq!(profile_summary(&s.profiles[0]), "crosshair off · theme Noraway dark");
        s.set_optimizer_for("valorant", on());
        s.set_optimizer_for("cs2", on());
        s.set_optimizer_for("roblox", GameOptimizerSettings::off());
        assert!(load_profile(&mut s, &id));
        assert!(!s.optimizer_for("valorant").enabled);
        assert!(!s.optimizer_for("cs2").enabled);
        // A game that was not in the profile goes back to the default (off).
        assert!(!s.optimizer_for("roblox").enabled);

        // Profiles saved before the map: old per-game fields migrate into it.
        let old = serde_json::json!({
            "profiles": [{
                "id": "profile-old", "name": "Old",
                "optimizer": { "enabled": true },
                "rocketLeagueOptimizer": { "enabled": false, "powerPlan": true },
                "optimizerValorant": { "enabled": true, "priority": "above-normal" }
            }]
        });
        let migrated = migrate_state(Some(&old));
        assert_eq!(migrated.profiles.len(), 1);
        let p = &migrated.profiles[0];
        assert!(p.optimizers.get("fortnite").unwrap().enabled);
        assert!(!p.optimizers.get("rocket-league").unwrap().enabled);
        assert!(p.optimizers.get("rocket-league").unwrap().power_plan);
        assert_eq!(
            p.optimizers.get("valorant").unwrap().priority,
            OptimizerPriority::AboveNormal
        );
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
                {
                    "id": "profile-1", "name": "Good",
                    "presets": [{ "id": "p-custom", "name": "My edit", "sequenceId": "seq-1" }],
                    "sequences": [{ "id": "seq-1", "actions": [{ "id": "a1", "type": "key", "key": "G", "down": true }] }],
                    "crosshair": { "enabled": true }
                }
            ]
        });
        let s = migrate_state(Some(&raw));
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].id, "profile-1");
        assert!(s.profiles[0].crosshair.enabled);
        assert!(s.active_profile_id.is_empty());
        let json = serde_json::to_value(&s.profiles[0]).unwrap();
        assert!(json.get("presets").is_none());
        assert!(json.get("sequences").is_none());
        assert!(json.get("controllerBindings").is_none());
    }

    #[test]
    fn deleting_a_profile_unmaps_games_that_used_it() {
        let mut s = create_default_state();
        let id = save_profile(&mut s, "Fortnite");
        s.game_profiles.insert("fortnite".into(), id.clone());
        s.game_profiles.insert("my-indie-game".into(), id.clone());
        assert!(delete_profile(&mut s, &id));
        assert!(s.game_profiles.is_empty());
    }

    #[test]
    fn game_setup_snapshot_keeps_the_active_profile_id_alone() {
        let mut s = state_with_profiles();
        let id = save_profile(&mut s, "Fortnite");
        let setup = GameSetup::capture(&s);
        let theme_before = s.theme.clone();
        s.crosshair.enabled = false;
        s.theme.style = crate::theme::ThemeStyle::Ocean;
        s.set_optimizer_for("fortnite", GameOptimizerSettings::off());
        setup.apply(&mut s);
        assert!(s.crosshair.enabled);
        assert_eq!(s.theme, theme_before);
        assert!(s.optimizer_for("fortnite").enabled);
        assert_eq!(s.active_profile_id, id);
        let from_profile = s.profiles[0].setup();
        assert_eq!(from_profile.crosshair.selected_id, "ch-plus-green");
    }

    #[test]
    fn profiles_save_and_load_the_theme_and_old_profiles_leave_it_alone() {
        use crate::theme::ThemeStyle;
        let mut s = create_default_state();
        s.theme.style = ThemeStyle::MidnightBlade;
        s.theme.see_through = 0.4;
        s.crosshair.enabled = true;
        let id = save_profile(&mut s, "Blade");
        s.theme.style = ThemeStyle::Ocean;
        s.theme.see_through = 0.0;
        assert!(load_profile(&mut s, &id));
        assert_eq!(s.theme.style, ThemeStyle::MidnightBlade);
        assert_eq!(s.theme.see_through, 0.4);
        assert!(profile_summary(&s.profiles[0]).contains(&format!("theme {}", s.theme.style_name())));

        // A profile made before themes were saved leaves the current theme alone.
        let old = serde_json::json!({
            "profiles": [{ "id": "profile-old", "name": "Old", "crosshair": { "enabled": true } }],
            "theme": { "style": "crimson" }
        });
        let mut migrated = migrate_state(Some(&old));
        assert_eq!(migrated.profiles[0].theme, None);
        migrated.theme.style = ThemeStyle::Ocean;
        assert!(load_profile(&mut migrated, "profile-old"));
        assert!(migrated.crosshair.enabled);
        assert_eq!(migrated.theme.style, ThemeStyle::Ocean);
    }

    #[test]
    fn default_profile_is_cleared_when_deleted_or_missing() {
        let mut s = create_default_state();
        let id = save_profile(&mut s, "Default");
        s.default_profile_id = id.clone();
        assert!(delete_profile(&mut s, &id));
        assert!(s.default_profile_id.is_empty());

        let missing = serde_json::json!({
            "profiles": [{ "id": "profile-1", "name": "Mine" }],
            "defaultProfileId": "profile-gone"
        });
        assert!(migrate_state(Some(&missing)).default_profile_id.is_empty());
        let kept = serde_json::json!({
            "profiles": [{ "id": "profile-1", "name": "Mine" }],
            "defaultProfileId": "profile-1"
        });
        assert_eq!(migrate_state(Some(&kept)).default_profile_id, "profile-1");
    }
}
