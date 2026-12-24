//! Session log: time in each tracked game while Noraway runs, optimizer time,
//! the number of boosts, the peak input rate during the game and the power
//! plan the optimizer switched to.
//!
//! The numbers come from what Noraway already sees: the game process list
//! (Windows) and the live input rate. No game data is read. Games are keyed by
//! the same key as the optimizer, so catalog games and installed games that
//! Noraway found both get a row.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::games;
use crate::types::{OptimizerPhase, OptimizerStatus};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameSession {
    /// Game key, for example "fortnite".
    pub game: String,
    /// Display name shown in the session table.
    pub name: String,
    /// Seconds the game process was seen running while Noraway ran.
    pub seconds: f64,
    /// Seconds the optimizer was active for this game.
    pub boost_seconds: f64,
    /// How many times the optimizer became active.
    pub boosts: u64,
    /// Highest mouse + keyboard input rate seen while the game ran.
    pub peak_rate: f32,
    /// Last power plan the optimizer switched to (else empty).
    pub power_plan: String,
}

impl Default for GameSession {
    fn default() -> Self {
        Self {
            game: String::new(),
            name: String::new(),
            seconds: 0.0,
            boost_seconds: 0.0,
            boosts: 0,
            peak_rate: 0.0,
            power_plan: String::new(),
        }
    }
}

impl GameSession {
    pub fn for_game(game: &str) -> Self {
        Self {
            game: game.to_string(),
            name: games::name_for(game),
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.seconds <= 0.0
            && self.boost_seconds <= 0.0
            && self.boosts == 0
            && self.peak_rate <= 0.0
            && self.power_plan.is_empty()
    }
}

fn clean(mut s: GameSession) -> GameSession {
    let fix = |v: f64| if v.is_finite() && v > 0.0 { v } else { 0.0 };
    s.game = s.game.trim().to_string();
    s.name = s.name.trim().chars().take(48).collect();
    if s.name.is_empty() {
        s.name = games::name_for(&s.game);
    }
    s.seconds = fix(s.seconds);
    s.boost_seconds = fix(s.boost_seconds);
    s.peak_rate = fix(s.peak_rate as f64) as f32;
    s.power_plan = s.power_plan.chars().take(40).collect();
    s
}

fn catalog_rank(key: &str) -> usize {
    games::CATALOG
        .iter()
        .position(|g| g.key == key)
        .unwrap_or(usize::MAX)
}

/// Catalog games first in catalog order, then other games by name.
pub fn sort_sessions(mut list: Vec<GameSession>) -> Vec<GameSession> {
    list.sort_by(|a, b| {
        catalog_rank(&a.game)
            .cmp(&catalog_rank(&b.game))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.game.cmp(&b.game))
    });
    list
}

/// Clean the saved log. Bad entries and games with no numbers yet are dropped.
pub fn normalize_session_log(raw: Option<&Value>) -> Vec<GameSession> {
    let mut out: BTreeMap<String, GameSession> = BTreeMap::new();
    if let Some(list) = raw.and_then(Value::as_array) {
        for item in list {
            let Ok(parsed) = serde_json::from_value::<GameSession>(item.clone()) else {
                continue;
            };
            let cleaned = clean(parsed);
            if !games::valid_key(&cleaned.game) || cleaned.is_empty() {
                continue;
            }
            out.insert(cleaned.game.clone(), cleaned);
        }
    }
    sort_sessions(out.into_values().collect())
}

/// Short duration text for the session card: "42 s", "3 m 05 s", "1 h 12 m".
pub fn format_duration(seconds: f64) -> String {
    let s = if seconds.is_finite() && seconds > 0.0 {
        seconds.round() as u64
    } else {
        0
    };
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} m {:02} s", s / 60, s % 60)
    } else {
        format!("{} h {:02} m", s / 3600, (s % 3600) / 60)
    }
}

/// Live tracker for every game the optimizer sees. The UI calls `tick` about
/// 25 times per second and writes `log` into the state file every few seconds.
#[derive(Default)]
pub struct SessionTracker {
    sessions: BTreeMap<String, GameSession>,
    was_active: BTreeMap<String, bool>,
}

impl SessionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load the saved log (missing games start at zero).
    pub fn from_log(log: &[GameSession]) -> Self {
        let mut t = Self::new();
        for entry in log {
            let cleaned = clean(entry.clone());
            if games::valid_key(&cleaned.game) {
                t.sessions.insert(cleaned.game.clone(), cleaned);
            }
        }
        t
    }

    /// Games with numbers so far, catalog games first.
    pub fn log(&self) -> Vec<GameSession> {
        sort_sessions(
            self.sessions
                .values()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect(),
        )
    }

    /// One game's numbers (zeros when the game has no entry yet).
    pub fn session(&self, game: &str) -> GameSession {
        self.sessions
            .get(game)
            .cloned()
            .unwrap_or_else(|| GameSession::for_game(game))
    }

    /// Clear all numbers and keep counting from zero. The active boost flags
    /// stay, so a boost that is running right now is not counted twice.
    pub fn reset(&mut self) {
        self.sessions.clear();
    }

    /// Add elapsed time `dt_ms` to the running games and the active optimizers.
    /// Returns true when any number changed.
    pub fn tick(
        &mut self,
        dt_ms: f64,
        running: &[String],
        optimizers: &BTreeMap<String, OptimizerStatus>,
        live_rate: f32,
    ) -> bool {
        if !dt_ms.is_finite() || dt_ms <= 0.0 {
            return false;
        }
        // A long pause (sleep, debugger) must not count as game time.
        let dt = dt_ms.min(1000.0) / 1000.0;
        let mut changed = false;
        for key in running {
            if !games::valid_key(key) {
                continue;
            }
            let g = self
                .sessions
                .entry(key.clone())
                .or_insert_with(|| GameSession::for_game(key));
            g.seconds += dt;
            if live_rate.is_finite() && live_rate > g.peak_rate {
                g.peak_rate = live_rate;
            }
            changed = true;
        }
        let mut active_now: BTreeSet<String> = BTreeSet::new();
        for (key, status) in optimizers {
            if !games::valid_key(key) || status.phase != OptimizerPhase::Active {
                continue;
            }
            let g = self
                .sessions
                .entry(key.clone())
                .or_insert_with(|| GameSession::for_game(key));
            if !status.game_name.is_empty() && g.name != status.game_name {
                g.name = status.game_name.clone();
            }
            g.boost_seconds += dt;
            if !self.was_active.get(key).copied().unwrap_or(false) {
                g.boosts += 1;
            }
            if let Some(plan) = status.power_plan.as_ref() {
                if plan.switched && !plan.current.is_empty() && g.power_plan != plan.current {
                    g.power_plan = plan.current.clone();
                }
            }
            active_now.insert(key.clone());
            changed = true;
        }
        // Games whose optimizer just stopped are no longer in an active boost.
        let keys: Vec<String> = self.was_active.keys().cloned().collect();
        for key in keys {
            let active = active_now.contains(&key);
            if self.was_active.get(&key).copied().unwrap_or(false) != active {
                self.was_active.insert(key, active);
            }
        }
        for key in active_now {
            self.was_active.insert(key, true);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::optimizer::{OptimizerStatusInput, build_optimizer_status, empty_optimizer_status};
    use crate::types::{GameOptimizerSettings, OptimizerGame};

    fn running(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|k| k.to_string()).collect()
    }

    fn statuses() -> BTreeMap<String, OptimizerStatus> {
        games::CATALOG
            .iter()
            .map(|g| {
                (
                    g.key.to_string(),
                    empty_optimizer_status(g.key, g.name, &GameOptimizerSettings::default()),
                )
            })
            .collect()
    }

    #[test]
    fn counts_game_time_and_peak_rate_only_while_the_game_runs() {
        let mut t = SessionTracker::new();
        let st = statuses();
        let run = running(&["fortnite"]);
        assert!(t.tick(500.0, &run, &st, 900.0));
        assert!(t.tick(500.0, &run, &st, 1500.0));
        assert!(t.tick(500.0, &run, &st, 700.0));
        let f = t.session("fortnite");
        assert_eq!(f.name, "Fortnite");
        assert!((f.seconds - 1.5).abs() < 1e-9);
        assert_eq!(f.peak_rate, 1500.0);
        assert_eq!(f.boosts, 0);
        // Closed: time and peak stay, nothing is added.
        assert!(!t.tick(500.0, &[], &st, 5000.0));
        let f = t.session("fortnite");
        assert!((f.seconds - 1.5).abs() < 1e-9);
        assert_eq!(f.peak_rate, 1500.0);
    }

    #[test]
    fn counts_boost_time_boost_runs_and_power_plan() {
        let mut t = SessionTracker::new();
        let mut st = statuses();
        let run = running(&["rocket-league"]);
        let mut settings = GameOptimizerSettings::default();
        settings.power_plan = true;
        let mut active = build_optimizer_status(OptimizerStatusInput {
            game_key: "rocket-league".into(),
            game_name: "Rocket League".into(),
            settings,
            phase: OptimizerPhase::Active,
            game: Some(OptimizerGame {
                pid: 42,
                name: "RocketLeague.exe".into(),
                plan_changed: true,
                ..Default::default()
            }),
            noraway_priority: None,
            admin_required: false,
            error_code: None,
            note: None,
        });
        if let Some(p) = active.power_plan.as_mut() {
            p.switched = true;
            p.current = "High performance".into();
        }
        st.insert("rocket-league".into(), active.clone());
        t.tick(400.0, &run, &st, 100.0);
        t.tick(400.0, &run, &st, 100.0);
        let g = t.session("rocket-league");
        assert_eq!(g.boosts, 1);
        assert!((g.boost_seconds - 0.8).abs() < 1e-9);
        assert_eq!(g.power_plan, "High performance");

        // Optimizer off, then on again: a second boost run.
        st.insert(
            "rocket-league".into(),
            empty_optimizer_status("rocket-league", "Rocket League", &GameOptimizerSettings::off()),
        );
        t.tick(300.0, &run, &st, 100.0);
        st.insert("rocket-league".into(), active);
        t.tick(300.0, &run, &st, 100.0);
        let g = t.session("rocket-league");
        assert_eq!(g.boosts, 2);
        assert!((g.boost_seconds - 1.1).abs() < 1e-9);
    }

    #[test]
    fn long_pauses_are_not_counted_and_bad_values_are_zero() {
        let mut t = SessionTracker::new();
        let st = statuses();
        let run = running(&["fortnite"]);
        t.tick(60_000.0, &run, &st, 0.0);
        assert!((t.session("fortnite").seconds - 1.0).abs() < 1e-9);
        assert!(!t.tick(f64::NAN, &run, &st, 0.0));
        assert!(t.tick(500.0, &run, &st, f32::NAN));
        let g = t.session("fortnite");
        assert_eq!(g.peak_rate, 0.0);
        assert!((g.seconds - 1.5).abs() < 1e-9);
    }

    #[test]
    fn works_for_new_and_unknown_installed_games() {
        let mut t = SessionTracker::new();
        let mut st = statuses();
        let run = running(&["roblox", "my-indie-game"]);
        let mut active = empty_optimizer_status("roblox", "Roblox", &GameOptimizerSettings::default());
        active.phase = OptimizerPhase::Active;
        active.active = true;
        st.insert("roblox".into(), active);
        let mut extra = empty_optimizer_status("my-indie-game", "My Indie Game", &GameOptimizerSettings::default());
        extra.phase = OptimizerPhase::Active;
        extra.active = true;
        st.insert("my-indie-game".into(), extra);
        t.tick(500.0, &run, &st, 800.0);
        let r = t.session("roblox");
        assert_eq!(r.name, "Roblox");
        assert_eq!(r.boosts, 1);
        let e = t.session("my-indie-game");
        assert_eq!(e.name, "My Indie Game");
        assert!((e.seconds - 0.5).abs() < 1e-9);
        // Log order: catalog games first, then other games by name.
        let log = t.log();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].game, "roblox");
        assert_eq!(log[1].game, "my-indie-game");
    }

    #[test]
    fn saved_log_round_trips_and_clamps() {
        let mut t = SessionTracker::new();
        let st = statuses();
        let run = running(&["cs2"]);
        t.tick(60_500.0, &run, &st, 1200.0);
        let raw = serde_json::to_value(t.log()).unwrap();
        let back = normalize_session_log(Some(&raw));
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].game, "cs2");
        assert_eq!(back[0].name, "Counter-Strike 2");
        assert_eq!(back[0].seconds, 1.0);
        assert_eq!(back[0].peak_rate, 1200.0);

        let bad = serde_json::json!([
            { "game": "not a game", "seconds": 99.0 },
            { "game": "apex", "name": "Apex Legends", "seconds": -5.0, "boostSeconds": 12.0, "peakRate": -1.0, "boosts": 3, "powerPlan": "High performance" },
            { "game": "minecraft", "seconds": 0.0 },
            { "game": "fortnite", "seconds": 400.5, "boosts": 2 }
        ]);
        let cleaned = normalize_session_log(Some(&bad));
        assert_eq!(cleaned.len(), 2);
        assert_eq!(cleaned[0].game, "fortnite");
        assert_eq!(cleaned[0].seconds, 400.5);
        assert_eq!(cleaned[1].game, "apex");
        assert_eq!(cleaned[1].seconds, 0.0);
        assert_eq!(cleaned[1].boost_seconds, 12.0);
        assert_eq!(cleaned[1].peak_rate, 0.0);
        assert_eq!(cleaned[1].boosts, 3);
        assert_eq!(cleaned[1].power_plan, "High performance");
        assert!(normalize_session_log(None).is_empty());
    }

    #[test]
    fn tracker_loads_the_saved_log_and_resets() {
        let mut log = normalize_session_log(None);
        log.push(GameSession {
            game: "apex".into(),
            name: "Apex Legends".into(),
            seconds: 125.0,
            ..Default::default()
        });
        let mut t = SessionTracker::from_log(&log);
        assert_eq!(t.session("apex").seconds, 125.0);
        assert_eq!(t.session("fortnite").seconds, 0.0);
        t.reset();
        assert_eq!(t.session("apex").seconds, 0.0);
        assert!(t.log().is_empty());
    }

    #[test]
    fn durations_read_naturally() {
        assert_eq!(format_duration(0.0), "0 s");
        assert_eq!(format_duration(-4.0), "0 s");
        assert_eq!(format_duration(f64::NAN), "0 s");
        assert_eq!(format_duration(42.4), "42 s");
        assert_eq!(format_duration(185.0), "3 m 05 s");
        assert_eq!(format_duration(3720.0), "1 h 02 m");
    }
}
