//! Save and load the state file: `%APPDATA%\Noraway\noraway-state.json`.
//! The file from the old app name (`%APPDATA%\NEAR\near-state.json`) is read
//! once when the new file does not exist.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::defaults::{create_default_state, migrate_state};
use crate::types::{OptimizerSystemBackup, PersistedState};

/// Folder that holds the state file. On Windows this is `%APPDATA%\Noraway`.
pub fn state_dir() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("Noraway");
    }
    // Non-Windows fallback, used by the Linux preview and tests.
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("Noraway");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("Noraway");
    }
    PathBuf::from("Noraway")
}

pub fn state_file_path() -> PathBuf {
    state_dir().join("noraway-state.json")
}

/// The old app name's file, read once when the new file does not exist.
pub fn legacy_state_file_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("NEAR").join("near-state.json"))
}

pub fn state_to_json(state: &PersistedState) -> String {
    serde_json::to_string_pretty(state).unwrap_or_else(|_| "{}".to_string())
}

/// Write the file atomically: write a temp file, then rename over the old one.
pub fn save_state_to(path: &Path, state: &PersistedState) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, state_to_json(state))?;
    fs::rename(&tmp, path)
}

fn read_state_file(path: &Path) -> Option<PersistedState> {
    let text = fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(migrate_state(Some(&value)))
}

/// Load the first state file that exists. Falls back to the default state.
pub fn load_state_from(paths: &[PathBuf]) -> PersistedState {
    for path in paths {
        if let Some(state) = read_state_file(path) {
            return state;
        }
    }
    create_default_state()
}

pub fn load_state() -> PersistedState {
    let mut paths = vec![state_file_path()];
    if let Some(legacy) = legacy_state_file_path() {
        paths.push(legacy);
    }
    load_state_from(&paths)
}

pub fn save_state(state: &PersistedState) -> io::Result<()> {
    save_state_to(&state_file_path(), state)
}

/// Small crash-recovery file for the changes that are not tied to one game
/// process: suspended helper apps, the old power plan and network values.
pub fn system_backup_file_path() -> PathBuf {
    state_dir().join("optimizer-system-backup.json")
}

/// Read the system crash-recovery file. Missing or broken gives an empty backup.
pub fn load_system_backup() -> OptimizerSystemBackup {
    let Ok(text) = fs::read_to_string(system_backup_file_path()) else {
        return OptimizerSystemBackup::default();
    };
    serde_json::from_str::<OptimizerSystemBackup>(&text).unwrap_or_default()
}

/// Save the system crash-recovery file atomically. An empty backup removes the file.
pub fn save_system_backup(backup: &OptimizerSystemBackup) -> io::Result<()> {
    let path = system_backup_file_path();
    if backup.is_empty() {
        return match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        };
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(backup).unwrap_or_else(|_| "{}".to_string());
    fs::write(&tmp, text)?;
    fs::rename(&tmp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("noraway-test-{name}-{}", crate::defaults::uid("t")));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("Noraway").join("noraway-state.json");
        let mut state = create_default_state();
        state.profile_name = "Nyan".to_string();
        state.started = true;
        state.mouse.requested_rate_hz = 500;
        state.crosshair.enabled = true;
        state.crosshair.selected_id = "ch-plus-green".to_string();
        let mut rocket = crate::types::GameOptimizerSettings::default();
        rocket.power_plan = true;
        state.set_optimizer_for("rocket-league", rocket);
        state.set_optimizer_for("roblox", crate::types::GameOptimizerSettings::off());
        save_state_to(&path, &state).unwrap();
        assert!(path.exists());
        let loaded = load_state_from(&[path.clone()]);
        assert_eq!(loaded, state);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_broken_file_gives_defaults() {
        let dir = temp_dir("broken");
        let broken = dir.join("noraway-state.json");
        fs::write(&broken, "{ not json").unwrap();
        let state = load_state_from(&[broken.clone(), dir.join("missing.json")]);
        assert_eq!(state, create_default_state());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_file_with_macro_fields_loads_without_errors() {
        let dir = temp_dir("legacy-macros");
        let old = dir.join("near-state.json");
        let legacy = serde_json::json!({
            "profileName": "Old",
            "macrosEnabled": true,
            "toggleHotkey": "F9",
            "presets": [{ "id": "p-double-edit", "name": "Double edit", "sequenceId": "seq-double-edit" }],
            "sequences": [{ "id": "seq-double-edit", "actions": [{ "id": "a", "type": "key", "key": "G", "down": true }] }],
            "controllerBindings": [{ "id": "cb", "button": "y", "sequenceId": "seq-double-edit" }],
            "crosshair": { "enabled": true },
            "optimize": true,
            "optimizerGames": { "fortnite": { "enabled": false } }
        });
        fs::write(&old, legacy.to_string()).unwrap();
        let state = load_state_from(&[dir.join("noraway-state.json"), old]);
        assert_eq!(state.profile_name, "Old");
        assert!(state.crosshair.enabled);
        assert!(state.optimize);
        assert!(!state.optimizer_for("fortnite").enabled);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn first_readable_file_wins() {
        let dir = temp_dir("order");
        let new_file = dir.join("noraway-state.json");
        let old_file = dir.join("near-state.json");
        let mut new_state = create_default_state();
        new_state.profile_name = "New".to_string();
        let mut old_state = create_default_state();
        old_state.profile_name = "Old".to_string();
        fs::write(&old_file, state_to_json(&old_state)).unwrap();
        // Only the old file exists: it is read.
        assert_eq!(load_state_from(&[new_file.clone(), old_file.clone()]).profile_name, "Old");
        // Once the new file exists it wins.
        fs::write(&new_file, state_to_json(&new_state)).unwrap();
        assert_eq!(load_state_from(&[new_file, old_file]).profile_name, "New");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_paths_use_the_noraway_folder() {
        let file = state_file_path();
        assert_eq!(file.file_name().unwrap(), "noraway-state.json");
        assert_eq!(file.parent().unwrap().file_name().unwrap(), "Noraway");
        let backup = system_backup_file_path();
        assert_eq!(backup.file_name().unwrap(), "optimizer-system-backup.json");
        assert_eq!(backup.parent(), file.parent());
    }

    #[test]
    fn system_backup_round_trips_and_is_empty_when_clean() {
        use crate::types::{OptimizerSystemBackup, RegBackupValue, SuspendedHelper};
        let empty = OptimizerSystemBackup::default();
        assert!(empty.is_empty());
        let backup = OptimizerSystemBackup {
            power_plan_changed: true,
            original_power_plan: crate::optimizer::POWER_PLAN_BALANCED.to_string(),
            suspended_helpers: vec![SuspendedHelper { pid: 42, name: "chrome.exe".to_string() }],
            tcp_changed: true,
            tcp_backup: vec![RegBackupValue {
                path: "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{x}".to_string(),
                name: "TcpNoDelay".to_string(),
                existed: false,
                value: 0,
            }],
            netbios_changed: false,
            netbios_backup: Vec::new(),
            llmnr_backup: Some(RegBackupValue {
                path: "SOFTWARE\\Policies\\Microsoft\\Windows NT\\DNSClient".to_string(),
                name: "EnableMulticast".to_string(),
                existed: true,
                value: 1,
            }),
        };
        assert!(!backup.is_empty());
        let text = serde_json::to_string(&backup).unwrap();
        let back: OptimizerSystemBackup = serde_json::from_str(&text).unwrap();
        assert_eq!(back, backup);
        // Unknown or missing fields fall back to defaults.
        let partial: OptimizerSystemBackup = serde_json::from_str("{}").unwrap();
        assert!(partial.is_empty());
    }
}
