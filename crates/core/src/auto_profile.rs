//! Auto game profiles: when a mapped game process starts, load that game's
//! saved profile; when the game closes, put back the profile (or the live
//! settings) from before the switch. Windows finds the game processes in the
//! optimizer watcher and passes the running game keys in. This module is pure
//! logic and decisions, so it can be unit tested on any system.

use crate::games;
use crate::profiles::{GameSetup, load_profile};
use crate::types::PersistedState;

/// Profile id mapped to a game key, when that profile still exists.
pub fn mapped_profile<'a>(state: &'a PersistedState, game_key: &str) -> Option<&'a str> {
    let id = state.game_profiles.get(game_key)?;
    if id.is_empty() {
        return None;
    }
    state.profiles.iter().find(|p| &p.id == id).map(|p| p.id.as_str())
}

/// The profile set as the Default profile (used for games without their own
/// mapping), when it still exists.
pub fn default_profile<'a>(state: &'a PersistedState) -> Option<&'a str> {
    let id = state.default_profile_id.as_str();
    if id.is_empty() {
        return None;
    }
    state.profiles.iter().find(|p| p.id == id).map(|p| p.id.as_str())
}

/// First running game (in the order the watcher reports it, common games
/// first) that has a mapped profile.
pub fn running_mapped_game(state: &PersistedState, running: &[String]) -> Option<(String, String)> {
    for key in running {
        if let Some(id) = mapped_profile(state, key) {
            return Some((key.clone(), id.to_string()));
        }
    }
    None
}

/// What auto profiles should load right now. A running game with its own
/// mapped profile wins; when no running game has one, the Default profile is
/// used for the first running game that has none.
pub fn running_profile_target(state: &PersistedState, running: &[String]) -> Option<(String, String)> {
    let mut unmapped: Option<&String> = None;
    for key in running {
        if let Some(id) = mapped_profile(state, key) {
            return Some((key.clone(), id.to_string()));
        }
        if unmapped.is_none() {
            unmapped = Some(key);
        }
    }
    let key = unmapped?;
    let id = default_profile(state)?;
    Some((key.clone(), id.to_string()))
}

/// What was there before the auto switch: a saved profile, or the live
/// (maybe unsaved) settings.
#[derive(Clone)]
enum Before {
    Profile(String),
    Setup(GameSetup),
}

/// What an auto switch did. The UI shows it in a toast.
#[derive(Clone, Debug, PartialEq)]
pub enum AutoProfileOutcome {
    Loaded { game: String, name: String, profile: String },
    Restored { game: String, name: String },
}

/// Remembers the game that drives the current auto-loaded profile and what to
/// put back when it closes.
#[derive(Clone, Default)]
pub struct AutoProfileState {
    active_game: Option<String>,
    before: Option<Before>,
}

impl AutoProfileState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Game key whose mapped profile is loaded right now.
    pub fn active_game(&self) -> Option<&str> {
        self.active_game.as_deref()
    }

    /// Call on every poll with the running game keys. Returns `Some` when
    /// settings changed. A live settings snapshot or the active profile comes
    /// back when the game closes or the feature is switched off.
    pub fn update(&mut self, state: &mut PersistedState, running: &[String]) -> Option<AutoProfileOutcome> {
        let target = if state.auto_profiles {
            running_profile_target(state, running)
        } else {
            None
        };

        match (self.active_game.clone(), target) {
            (None, None) => None,
            (Some(old), None) => {
                match self.before.take() {
                    Some(Before::Profile(id)) => {
                        // The profile may have been deleted during the game.
                        let _ = load_profile(state, &id);
                    }
                    Some(Before::Setup(setup)) => {
                        setup.apply(state);
                        // The live settings from before the game are not a saved profile.
                        state.active_profile_id.clear();
                    }
                    None => {}
                }
                self.active_game = None;
                Some(AutoProfileOutcome::Restored {
                    name: games::name_for(&old),
                    game: old,
                })
            }
            (active, Some((game, profile_id))) => {
                // Stay on the current game: a profile loaded by hand during the
                // game must not be replaced again on the next poll.
                if active.as_deref() == Some(game.as_str()) {
                    return None;
                }
                let profile_name = state.profiles.iter().find(|p| p.id == profile_id)?.name.clone();
                if self.active_game.is_none() {
                    let saved = state
                        .profiles
                        .iter()
                        .any(|p| !state.active_profile_id.is_empty() && p.id == state.active_profile_id);
                    self.before = Some(if saved {
                        Before::Profile(state.active_profile_id.clone())
                    } else {
                        Before::Setup(GameSetup::capture(state))
                    });
                }
                if !load_profile(state, &profile_id) {
                    return None;
                }
                let name = games::name_for(&game);
                self.active_game = Some(game.clone());
                Some(AutoProfileOutcome::Loaded {
                    game,
                    name,
                    profile: profile_name,
                })
            }
        }
    }
}

/// Text for the toast after an auto switch.
pub fn outcome_text(outcome: &AutoProfileOutcome) -> String {
    match outcome {
        AutoProfileOutcome::Loaded { name, profile, .. } => {
            format!("{name} started: profile loaded: {profile}.")
        }
        AutoProfileOutcome::Restored { name, .. } => {
            format!("{name} closed: your previous profile or settings are back.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::create_default_state;
    use crate::profiles::save_profile;

    fn running(key: &str) -> Vec<String> {
        vec![key.to_string()]
    }

    fn on() -> crate::types::GameOptimizerSettings {
        let mut g = crate::types::GameOptimizerSettings::default();
        g.enabled = true;
        g
    }

    fn opt(state: &PersistedState, key: &str) -> bool {
        state.optimizer_for(key).enabled
    }

    #[test]
    fn mapped_game_loads_its_profile_and_puts_the_old_one_back() {
        let mut s = create_default_state();
        s.crosshair.enabled = true;
        s.crosshair.selected_id = "ch-plus-green".to_string();
        // The main setup keeps Fortnite's optimizer off.
        s.set_optimizer_for("fortnite", crate::types::GameOptimizerSettings::off());
        let main_id = save_profile(&mut s, "Main");
        s.crosshair.selected_id = "ch-dot-white".to_string();
        s.crosshair.enabled = false;
        // This game profile turns Fortnite's optimizer on.
        s.set_optimizer_for("fortnite", on());
        let game_id = save_profile(&mut s, "Fortnite");
        s.auto_profiles = true;
        s.game_profiles.insert("fortnite".into(), game_id.clone());
        // The player goes back to the Main profile.
        assert!(load_profile(&mut s, &main_id));
        assert!(!opt(&s, "fortnite"));

        let mut auto = AutoProfileState::new();
        let out = auto.update(&mut s, &running("fortnite"));
        assert_eq!(
            out,
            Some(AutoProfileOutcome::Loaded {
                game: "fortnite".into(),
                name: "Fortnite".into(),
                profile: "Fortnite".into()
            })
        );
        assert!(opt(&s, "fortnite"));
        assert!(!s.crosshair.enabled);
        assert_eq!(auto.active_game(), Some("fortnite"));

        // Still running: nothing happens again.
        assert_eq!(auto.update(&mut s, &running("fortnite")), None);

        // Game closes: the Main profile comes back.
        let out = auto.update(&mut s, &[]);
        assert_eq!(
            out,
            Some(AutoProfileOutcome::Restored {
                game: "fortnite".into(),
                name: "Fortnite".into()
            })
        );
        assert!(s.crosshair.enabled);
        assert_eq!(s.crosshair.selected_id, "ch-plus-green");
        assert!(!opt(&s, "fortnite"));
        assert_eq!(s.active_profile_id, main_id);
        assert!(auto.active_game().is_none());
    }

    #[test]
    fn unsaved_live_settings_come_back_when_no_profile_was_loaded() {
        let mut s = create_default_state();
        s.set_optimizer_for("fortnite", on());
        let f_id = save_profile(&mut s, "Fortnite");
        // Start from live, unsaved settings: no profile is active.
        s.active_profile_id.clear();
        s.crosshair.enabled = true;
        s.crosshair.selected_id = "ch-plus-green".to_string();
        s.set_optimizer_for("fortnite", crate::types::GameOptimizerSettings::off());
        s.auto_profiles = true;
        s.game_profiles.insert("fortnite".into(), f_id.clone());

        let mut auto = AutoProfileState::new();
        assert!(matches!(
            auto.update(&mut s, &running("fortnite")),
            Some(AutoProfileOutcome::Loaded { .. })
        ));
        assert!(!s.crosshair.enabled);
        assert!(opt(&s, "fortnite"));

        assert!(matches!(
            auto.update(&mut s, &[]),
            Some(AutoProfileOutcome::Restored { .. })
        ));
        assert!(s.crosshair.enabled);
        assert_eq!(s.crosshair.selected_id, "ch-plus-green");
        assert!(!opt(&s, "fortnite"));
        assert!(s.active_profile_id.is_empty());
    }

    #[test]
    fn off_feature_and_missing_profiles_change_nothing() {
        let mut s = create_default_state();
        let id = save_profile(&mut s, "Valorant");
        s.auto_profiles = true;
        s.active_profile_id.clear();
        s.game_profiles.insert("valorant".into(), id.clone());

        // Feature off: nothing loads.
        s.auto_profiles = false;
        let mut auto = AutoProfileState::new();
        assert_eq!(auto.update(&mut s, &running("valorant")), None);

        // Feature on but the game has no mapping: nothing loads.
        s.auto_profiles = true;
        s.game_profiles.clear();
        assert_eq!(auto.update(&mut s, &running("valorant")), None);

        // Mapping to a deleted profile is ignored.
        s.game_profiles.insert("cs2".into(), "profile-gone".into());
        assert_eq!(auto.update(&mut s, &running("cs2")), None);
        assert_eq!(running_mapped_game(&s, &running("cs2")), None);
    }

    #[test]
    fn switching_off_while_a_game_runs_restores_the_old_settings() {
        let mut s = create_default_state();
        let id = save_profile(&mut s, "Apex");
        s.active_profile_id.clear();
        s.crosshair.enabled = true;
        s.auto_profiles = true;
        s.game_profiles.insert("apex".into(), id);

        let mut auto = AutoProfileState::new();
        assert!(auto.update(&mut s, &running("apex")).is_some());
        assert!(!s.crosshair.enabled);
        s.auto_profiles = false;
        assert_eq!(
            auto.update(&mut s, &running("apex")),
            Some(AutoProfileOutcome::Restored {
                game: "apex".into(),
                name: "Apex Legends".into()
            })
        );
        assert!(s.crosshair.enabled);
    }

    #[test]
    fn a_second_mapped_game_switches_profile_and_keeps_the_first_snapshot() {
        let mut s = create_default_state();
        let a = save_profile(&mut s, "Rocket");
        s.crosshair.enabled = true;
        let b = save_profile(&mut s, "Fortnite");
        s.crosshair.enabled = false;
        s.active_profile_id.clear();
        s.crosshair.enabled = true; // live setting that must come back
        s.auto_profiles = true;
        s.game_profiles.insert("rocket-league".into(), a.clone());
        s.game_profiles.insert("fortnite".into(), b.clone());

        let mut auto = AutoProfileState::new();
        let both = vec!["rocket-league".to_string(), "fortnite".to_string()];
        // First in the running list wins.
        assert!(matches!(
            auto.update(&mut s, &both),
            Some(AutoProfileOutcome::Loaded { game, .. }) if game == "rocket-league"
        ));
        assert_eq!(s.active_profile_id, a);

        // Same list again: nothing changes.
        assert_eq!(auto.update(&mut s, &both), None);
        assert_eq!(s.active_profile_id, a);

        // Fortnite comes first in the list now: switch to its profile.
        let fortnite_first = vec!["fortnite".to_string(), "rocket-league".to_string()];
        assert!(matches!(
            auto.update(&mut s, &fortnite_first),
            Some(AutoProfileOutcome::Loaded { game, .. }) if game == "fortnite"
        ));
        assert_eq!(s.active_profile_id, b);

        // Both closed: the live pre-game setting comes back, not a profile.
        assert_eq!(
            auto.update(&mut s, &[]),
            Some(AutoProfileOutcome::Restored {
                game: "fortnite".into(),
                name: "Fortnite".into()
            })
        );
        assert!(s.crosshair.enabled);
        assert!(s.active_profile_id.is_empty());
    }

    #[test]
    fn newer_games_and_unknown_installed_games_work_by_key() {
        let mut s = create_default_state();
        let id = save_profile(&mut s, "Roblox");
        s.active_profile_id.clear();
        s.auto_profiles = true;
        s.game_profiles.insert("roblox".into(), id);
        let mut auto = AutoProfileState::new();
        let out = auto.update(&mut s, &running("roblox"));
        assert_eq!(outcome_text(&out.unwrap()), "Roblox started: profile loaded: Roblox.");
        assert_eq!(auto.active_game(), Some("roblox"));
        // Unknown installed game with a saved mapping also works.
        let id2 = save_profile(&mut s, "Indie");
        s.game_profiles.insert("my-indie-game".into(), id2);
        let out = auto.update(&mut s, &running("my-indie-game"));
        assert_eq!(
            out,
            Some(AutoProfileOutcome::Loaded {
                game: "my-indie-game".into(),
                name: "My Indie Game".into(),
                profile: "Indie".into()
            })
        );
    }

    #[test]
    fn default_profile_is_used_for_games_without_their_own_profile() {
        use crate::theme::ThemeStyle;
        let mut s = create_default_state();
        // The Default profile: crosshair off, Ocean theme.
        s.crosshair.enabled = false;
        s.theme.style = ThemeStyle::Ocean;
        let default_id = save_profile(&mut s, "Everyday");
        s.default_profile_id = default_id.clone();
        // A profile picked for Fortnite: crosshair on, Crimson theme.
        s.crosshair.enabled = true;
        s.theme.style = ThemeStyle::Crimson;
        let f_id = save_profile(&mut s, "Fortnite");
        s.game_profiles.insert("fortnite".into(), f_id.clone());
        // Live, unsaved settings: crosshair on, Light theme, no active profile.
        s.active_profile_id.clear();
        s.crosshair.enabled = true;
        s.theme.style = ThemeStyle::Light;
        s.auto_profiles = true;

        let mut auto = AutoProfileState::new();
        // Rocket League has no profile of its own: the Default profile loads.
        let out = auto.update(&mut s, &running("rocket-league"));
        assert!(matches!(
            out,
            Some(AutoProfileOutcome::Loaded { ref game, ref profile, .. })
                if game == "rocket-league" && profile == "Everyday"
        ));
        assert!(!s.crosshair.enabled);
        assert_eq!(s.theme.style, ThemeStyle::Ocean);
        assert_eq!(s.active_profile_id, default_id);

        // Fortnite starts too: its own profile wins over the Default profile.
        let both = vec!["rocket-league".to_string(), "fortnite".to_string()];
        let out = auto.update(&mut s, &both);
        assert!(matches!(
            out,
            Some(AutoProfileOutcome::Loaded { ref game, ref profile, .. })
                if game == "fortnite" && profile == "Fortnite"
        ));
        assert!(s.crosshair.enabled);
        assert_eq!(s.theme.style, ThemeStyle::Crimson);
        assert_eq!(s.active_profile_id, f_id);

        // Both close: the live settings from before come back, theme included.
        assert!(matches!(
            auto.update(&mut s, &[]),
            Some(AutoProfileOutcome::Restored { .. })
        ));
        assert!(s.crosshair.enabled);
        assert_eq!(s.theme.style, ThemeStyle::Light);
        assert!(s.active_profile_id.is_empty());
    }

    #[test]
    fn no_default_profile_means_games_without_a_mapping_change_nothing() {
        let mut s = create_default_state();
        let id = save_profile(&mut s, "Everyday");
        let _ = id;
        s.active_profile_id.clear();
        s.auto_profiles = true;
        assert!(running_profile_target(&s, &running("rocket-league")).is_none());
        let mut auto = AutoProfileState::new();
        assert_eq!(auto.update(&mut s, &running("rocket-league")), None);
        // A marker for a profile that no longer exists is ignored.
        s.default_profile_id = "profile-gone".to_string();
        assert!(default_profile(&s).is_none());
        assert!(running_profile_target(&s, &running("rocket-league")).is_none());
    }

    #[test]
    fn outcome_text_names_the_game() {
        assert!(outcome_text(&AutoProfileOutcome::Loaded {
            game: "cs2".into(),
            name: "Counter-Strike 2".into(),
            profile: "CS".into()
        })
        .contains("Counter-Strike 2 started"));
        assert!(outcome_text(&AutoProfileOutcome::Restored {
            game: "apex".into(),
            name: "Apex Legends".into()
        })
        .contains("Apex Legends closed"));
        assert_eq!(games::name_for("rocket-league"), "Rocket League");
    }
}
