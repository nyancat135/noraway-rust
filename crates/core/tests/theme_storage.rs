//! Theme storage tests: the chosen style, the custom colours and the
//! animation switch must survive a save and load, and old or broken files
//! must fall back to the dark default.

use std::fs;
use std::path::PathBuf;

use noraway_core::presets::create_default_state;
use noraway_core::state::{load_state_from, save_state_to};
use noraway_core::theme::{CustomColors, ThemeState, ThemeStyle};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "noraway-theme-test-{name}-{}",
        noraway_core::presets::uid("t")
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn theme_survives_save_and_load() {
    let dir = temp_dir("custom");
    let path = dir.join("Noraway").join("noraway-state.json");
    let mut state = create_default_state();
    state.theme = ThemeState {
        style: ThemeStyle::Custom,
        custom: CustomColors {
            bg: "#102030".into(),
            card: "#203040".into(),
            accent: "#ff5fa2".into(),
            accent2: "#39c5bb".into(),
            text: "#f0f0f0".into(),
            border: "#405060".into(),
        },
        animations: false,
    };
    save_state_to(&path, &state).unwrap();
    let loaded = load_state_from(&[path.clone()]);
    assert_eq!(loaded.theme, state.theme);
    assert_eq!(loaded.theme.style, ThemeStyle::Custom);
    assert!(!loaded.theme.animations);
    assert_eq!(loaded.theme.colors().accent, "#ff5fa2");
    assert_eq!(loaded.theme.colors().accent2, "#39c5bb");

    // A built-in style also survives a restart.
    let mut state2 = create_default_state();
    state2.theme.style = ThemeStyle::Miku;
    state2.theme.animations = true;
    save_state_to(&path, &state2).unwrap();
    let loaded2 = load_state_from(&[path.clone()]);
    assert_eq!(loaded2.theme.style, ThemeStyle::Miku);
    assert!(loaded2.theme.animations);
    assert_eq!(loaded2.theme.colors().accent, "#39c5bb");
    assert_eq!(loaded2.theme.colors().accent2, "#ff5fa2");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn old_state_file_without_theme_gets_the_dark_default() {
    let dir = temp_dir("old");
    let path = dir.join("noraway-state.json");
    // A state file from before themes existed.
    fs::write(&path, r#"{ "profileName": "Nyan", "started": true }"#).unwrap();
    let loaded = load_state_from(&[path.clone()]);
    assert_eq!(loaded.profile_name, "Nyan");
    assert!(loaded.started);
    assert_eq!(loaded.theme, ThemeState::default());
    assert_eq!(loaded.theme.style, ThemeStyle::Dark);
    assert!(loaded.theme.animations);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bad_theme_values_fall_back_safely() {
    let dir = temp_dir("bad");
    let path = dir.join("noraway-state.json");
    fs::write(
        &path,
        r#"{ "theme": { "style": "nope", "animations": 5, "custom": { "bg": "oops" } } }"#,
    )
    .unwrap();
    let loaded = load_state_from(&[path.clone()]);
    assert_eq!(loaded.theme.style, ThemeStyle::Dark);
    assert!(loaded.theme.animations);
    assert_eq!(loaded.theme.custom.bg, "#0d0d0f");
    let _ = fs::remove_dir_all(&dir);
}
