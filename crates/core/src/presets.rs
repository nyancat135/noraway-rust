//! Default presets, default state and migration of saved state files.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::crosshair::{create_default_crosshair, migrate_crosshair};
use crate::optimizer::{
    normalize_optimizer_settings, normalize_pending_restore, normalize_rocket_league_optimizer_settings,
};
use crate::types::*;

pub const PRESET_NAMES: [&str; 9] = [
    "Double edit",
    "Reset edit",
    "Pick up",
    "Build pullout",
    "Drag edit",
    "Piece pullout",
    "Normal edit",
    "Elevator 90s",
    "Pain mantle",
];

pub const DEFAULT_DEVICE_NAME: &str = "Logitech PRO X SUPERLIGHT";

static UID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Short unique id, e.g. "act-m5x1k2-3f9a".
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

pub fn create_key_action(key: &str, down: bool) -> MacroAction {
    MacroAction::Key {
        id: uid("act"),
        key: key.to_string(),
        down,
    }
}

pub fn create_mouse_action(button: MacroMouseButton, down: bool) -> MacroAction {
    MacroAction::Mouse {
        id: uid("act"),
        button,
        down,
    }
}

pub fn create_move_action(dx: i32, dy: i32) -> MacroAction {
    MacroAction::Move {
        id: uid("act"),
        dx,
        dy,
    }
}

pub fn create_pad_action(button: PadButton, key: &str, down: bool) -> MacroAction {
    MacroAction::Pad {
        id: uid("act"),
        button,
        key: key.to_string(),
        down,
    }
}

pub fn create_delay_action(ms: u32) -> MacroAction {
    MacroAction::Delay {
        id: uid("act"),
        ms,
    }
}

fn game_buttons(edit: &str, select: &str, confirm: &str) -> GameButtons {
    GameButtons {
        keyboard: SlotButtons::new(edit, select, confirm),
        playstation: SlotButtons::new("Square", "Cross", "Cross"),
        xbox: SlotButtons::new("X", "A", "A"),
        switch: SlotButtons::new("Y", "B", "B"),
    }
}

fn k(id: &str, key: &str, down: bool) -> MacroAction {
    MacroAction::Key {
        id: id.to_string(),
        key: key.to_string(),
        down,
    }
}

fn m(id: &str, button: MacroMouseButton, down: bool) -> MacroAction {
    MacroAction::Mouse {
        id: id.to_string(),
        button,
        down,
    }
}

fn d(id: &str, ms: u32) -> MacroAction {
    MacroAction::Delay {
        id: id.to_string(),
        ms,
    }
}

fn p(id: &str, button: PadButton, key: &str, down: bool) -> MacroAction {
    MacroAction::Pad {
        id: id.to_string(),
        button,
        key: key.to_string(),
        down,
    }
}

struct PresetSeed {
    id: &'static str,
    name: &'static str,
    enabled: bool,
    include: bool,
    trigger: &'static str,
    playback: PlaybackMode,
    hold: u32,
    gap: u32,
    confirm_on_release: bool,
    hold_until_release: bool,
    game_buttons: GameButtons,
    actions: Vec<MacroAction>,
}

/// Old Drag edit sequence (tap): edit, W, left click, right click.
/// Kept only so saved state can be upgraded to the hold version.
fn legacy_drag_edit_actions() -> Vec<MacroAction> {
    use MacroMouseButton::{Left, Right};
    vec![
        k("dr-1", "G", true), d("dr-2", 25), k("dr-3", "G", false),
        k("dr-4", "W", true), d("dr-5", 120), k("dr-6", "W", false),
        m("dr-7", Left, true), d("dr-8", 30), m("dr-9", Left, false),
        d("dr-10", 40),
        m("dr-11", Right, true), d("dr-12", 30), m("dr-13", Right, false),
    ]
}

/// Drag edit (hold): edit key down, then left mouse button down, and both stay
/// down until the trigger is released. Releases are sent on release, in
/// reverse order: left mouse up, then edit key up.
fn drag_edit_actions() -> Vec<MacroAction> {
    use MacroMouseButton::Left;
    vec![k("dr-1", "G", true), d("dr-2", 20), m("dr-3", Left, true)]
}

fn seeds() -> Vec<PresetSeed> {
    use MacroMouseButton::{Left, Right};
    use PadButton::{A, Y};
    use PlaybackMode::{Hold, Tap};
    vec![
        PresetSeed {
            id: "p-double-edit",
            name: "Double edit",
            enabled: true,
            include: true,
            trigger: "S",
            playback: Tap,
            hold: 5,
            gap: 5,
            confirm_on_release: true,
            hold_until_release: false,
            game_buttons: game_buttons("G", "Left click", "G"),
            actions: vec![
                k("de-1", "G", true), d("de-2", 25), k("de-3", "G", false),
                m("de-4", Left, true), d("de-5", 25), m("de-6", Left, false),
                d("de-7", 90),
                k("de-8", "G", true), d("de-9", 25), k("de-10", "G", false),
                m("de-11", Left, true), d("de-12", 25), m("de-13", Left, false),
            ],
        },
        PresetSeed {
            id: "p-reset-edit",
            name: "Reset edit",
            enabled: true,
            include: true,
            trigger: "R",
            playback: Tap,
            hold: 5,
            gap: 5,
            confirm_on_release: false,
            hold_until_release: false,
            game_buttons: game_buttons("G", "Left click", "Right click"),
            actions: vec![
                k("re-1", "G", true), d("re-2", 25), k("re-3", "G", false),
                m("re-4", Right, true), d("re-5", 25), m("re-6", Right, false),
                d("re-7", 70),
                k("re-8", "G", true), d("re-9", 25), k("re-10", "G", false),
                m("re-11", Left, true), d("re-12", 25), m("re-13", Left, false),
            ],
        },
        PresetSeed {
            id: "p-pick-up",
            name: "Pick up",
            enabled: true,
            include: true,
            trigger: "F",
            playback: Tap,
            hold: 5,
            gap: 5,
            confirm_on_release: false,
            hold_until_release: false,
            game_buttons: game_buttons("F", "Left click", "F"),
            actions: vec![k("pu-1", "F", true), d("pu-2", 30), k("pu-3", "F", false)],
        },
        PresetSeed {
            id: "p-build-pullout",
            name: "Build pullout",
            enabled: true,
            include: true,
            trigger: "B",
            playback: Tap,
            hold: 5,
            gap: 5,
            confirm_on_release: false,
            hold_until_release: false,
            game_buttons: game_buttons("Q", "Left click", "Q"),
            actions: vec![
                k("bp-1", "Q", true), d("bp-2", 30), k("bp-3", "Q", false),
                m("bp-4", Left, true), d("bp-5", 30), m("bp-6", Left, false),
                d("bp-7", 220),
                k("bp-8", "Q", true), d("bp-9", 30), k("bp-10", "Q", false),
            ],
        },
        PresetSeed {
            id: "p-drag-edit",
            name: "Drag edit",
            enabled: true,
            include: true,
            trigger: "T",
            playback: Hold,
            hold: 5,
            gap: 5,
            confirm_on_release: false,
            hold_until_release: true,
            game_buttons: game_buttons("G", "Left click", "Right click"),
            actions: drag_edit_actions(),
        },
        PresetSeed {
            id: "p-piece-pullout",
            name: "Piece pullout",
            enabled: true,
            include: true,
            trigger: "V",
            playback: Tap,
            hold: 5,
            gap: 5,
            confirm_on_release: false,
            hold_until_release: false,
            game_buttons: game_buttons("Q", "Left click", "Q"),
            actions: vec![
                k("pp-1", "Q", true), d("pp-2", 30), k("pp-3", "Q", false),
                m("pp-4", Left, true), d("pp-5", 30), m("pp-6", Left, false),
                d("pp-7", 180),
                k("pp-8", "Q", true), d("pp-9", 30), k("pp-10", "Q", false),
                d("pp-11", 60),
                m("pp-12", Left, true), d("pp-13", 30), m("pp-14", Left, false),
            ],
        },
        PresetSeed {
            id: "p-normal-edit",
            name: "Normal edit",
            enabled: true,
            include: false,
            trigger: "N",
            playback: Tap,
            hold: 5,
            gap: 5,
            confirm_on_release: false,
            hold_until_release: false,
            game_buttons: game_buttons("G", "Left click", "Left click"),
            actions: vec![
                k("ne-1", "G", true), d("ne-2", 25), k("ne-3", "G", false),
                m("ne-4", Left, true), d("ne-5", 25), m("ne-6", Left, false),
            ],
        },
        PresetSeed {
            id: "p-elevator-90s",
            name: "Elevator 90s",
            enabled: true,
            include: false,
            trigger: "Y",
            playback: Hold,
            hold: 5,
            gap: 30,
            confirm_on_release: false,
            hold_until_release: false,
            game_buttons: game_buttons("Space", "Left click", "F"),
            actions: vec![
                k("el-1", "W", true), d("el-2", 60), k("el-3", "W", false),
                k("el-4", "Space", true), d("el-5", 40), k("el-6", "Space", false),
                d("el-7", 300),
                k("el-8", "Space", true), d("el-9", 40), k("el-10", "Space", false),
                d("el-11", 40),
                k("el-12", "F", true), d("el-13", 30), k("el-14", "F", false),
            ],
        },
        PresetSeed {
            id: "p-pain-mantle",
            name: "Pain mantle",
            enabled: false,
            include: false,
            trigger: "U",
            playback: Tap,
            hold: 5,
            gap: 5,
            confirm_on_release: false,
            hold_until_release: false,
            game_buttons: game_buttons("Space", "Left click", "F"),
            actions: vec![
                k("pm-1", "Space", true), d("pm-2", 40), k("pm-3", "Space", false),
                d("pm-4", 120),
                p("pm-5", Y, "G", true), d("pm-6", 30), p("pm-7", Y, "G", false),
                p("pm-8", A, "F", true), d("pm-9", 30), p("pm-10", A, "F", false),
            ],
        },
    ]
}

pub fn create_default_state() -> PersistedState {
    let list = seeds();
    let mut sequences = Vec::new();
    let mut presets = Vec::new();
    for s in list {
        let seq_id = format!("seq-{}", s.id.trim_start_matches("p-"));
        sequences.push(Sequence {
            id: seq_id.clone(),
            name: s.name.to_string(),
            actions: s.actions,
        });
        presets.push(Preset {
            id: s.id.to_string(),
            name: s.name.to_string(),
            enabled: s.enabled,
            include_in_playback: s.include,
            trigger: PresetTrigger::key(s.trigger),
            playback: s.playback,
            button_hold_ms: s.hold,
            repeat_gap_ms: s.gap,
            repeat_count: 0,
            confirm_on_release: s.confirm_on_release,
            hold_until_release: s.hold_until_release,
            sequence_id: seq_id,
            game_buttons: s.game_buttons,
        });
    }
    PersistedState {
        version: 1,
        profile_name: "Player".to_string(),
        started: false,
        macros_enabled: false,
        presets,
        sequences,
        controller_bindings: Vec::new(),
        mouse: MouseSettings {
            device_name: DEFAULT_DEVICE_NAME.to_string(),
            requested_rate_hz: 1000,
            raw_button_input: true,
            mode: MouseMode::Macros,
        },
        crosshair: create_default_crosshair(),
        optimize: false,
        optimizer: FortniteOptimizerSettings::default(),
        optimizer_pending_restore: None,
        rocket_league_optimizer: RocketLeagueOptimizerSettings::default(),
        rocket_league_pending_restore: None,
        optimizer_valorant: FortniteOptimizerSettings::default(),
        optimizer_valorant_pending_restore: None,
        optimizer_cs2: FortniteOptimizerSettings::default(),
        optimizer_cs2_pending_restore: None,
        optimizer_apex: FortniteOptimizerSettings::default(),
        optimizer_apex_pending_restore: None,
        ui: UiState {
            selected_preset_id: "p-double-edit".to_string(),
            bind_tab: BindTab::Keyboard,
            controller_tab: BindTab::Xbox,
            controller_button: PadButton::A,
        },
        theme: crate::theme::ThemeState::default(),
        profiles: Vec::new(),
        active_profile_id: String::new(),
        tray: TraySettings::default(),
        toggle_hotkey: "F9".to_string(),
        first_run_tour_done: false,
        update_check: UpdateCheckMode::Launch,
        last_update_check_unix: 0,
    }
}

pub fn unique_preset_name(state: &PersistedState, base: &str) -> String {
    let has = |name: &str| state.presets.iter().any(|p| p.name == name);
    if !has(base) {
        return base.to_string();
    }
    for i in 2..1000 {
        let candidate = format!("{base} {i}");
        if !has(&candidate) {
            return candidate;
        }
    }
    format!("{base} {}", uid("n"))
}

pub fn create_preset(state: &PersistedState) -> (Preset, Sequence) {
    let name = unique_preset_name(state, "New preset");
    let seq_id = uid("seq");
    let preset = Preset {
        id: uid("p"),
        name: name.clone(),
        enabled: true,
        include_in_playback: true,
        trigger: PresetTrigger::key(""),
        playback: PlaybackMode::Tap,
        button_hold_ms: 5,
        repeat_gap_ms: 5,
        repeat_count: 0,
        confirm_on_release: false,
        hold_until_release: false,
        sequence_id: seq_id.clone(),
        game_buttons: game_buttons("G", "Left click", "G"),
    };
    let sequence = Sequence {
        id: seq_id,
        name,
        actions: Vec::new(),
    };
    (preset, sequence)
}

pub fn create_controller_binding(button: PadButton, name: &str) -> (ControllerBinding, Sequence) {
    let seq_id = uid("seq");
    let name = if name.is_empty() { "Controller macro" } else { name };
    (
        ControllerBinding {
            id: uid("cb"),
            button,
            name: name.to_string(),
            playback: ControllerBindingMode::Once,
            repeat_gap_ms: 250,
            sequence_id: seq_id.clone(),
        },
        Sequence {
            id: seq_id,
            name: name.to_string(),
            actions: Vec::new(),
        },
    )
}

/// Single-letter key names are stored in upper case ("f" -> "F"), so saved,
/// imported and hand-edited files match the key table.
fn canonical_key(code: &str) -> String {
    let bytes = code.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_alphabetic() {
        (bytes[0].to_ascii_uppercase() as char).to_string()
    } else {
        code.to_string()
    }
}

fn field<T: DeserializeOwned>(obj: &serde_json::Map<String, Value>, name: &str) -> Option<T> {
    obj.get(name).and_then(|v| serde_json::from_value(v.clone()).ok())
}

fn clamp_u32(v: i64, min: i64, max: i64, _fallback: u32) -> u32 {
    v.clamp(min, max) as u32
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
        let name: String = name.chars().take(40).collect();
        s.profile_name = if name.trim().is_empty() { "Player".to_string() } else { name };
    }
    if let Some(v) = field::<bool>(obj, "started") {
        s.started = v;
    }
    if let Some(v) = field::<bool>(obj, "macrosEnabled") {
        s.macros_enabled = v;
    }
    if let Some(v) = field::<bool>(obj, "optimize") {
        s.optimize = v;
    }

    // Sequences: keep valid ones, clamp delays.
    if let Some(list) = obj.get("sequences").and_then(Value::as_array) {
        let mut seqs: Vec<Sequence> = Vec::new();
        for item in list {
            let Some(so) = item.as_object() else { continue };
            let Some(id) = so.get("id").and_then(Value::as_str) else { continue };
            let Some(actions_raw) = so.get("actions").and_then(Value::as_array) else { continue };
            let mut actions: Vec<MacroAction> = Vec::new();
            for a in actions_raw {
                let Some(ao) = a.as_object() else { continue };
                let (Some(aid), Some(atype)) = (
                    ao.get("id").and_then(Value::as_str),
                    ao.get("type").and_then(Value::as_str),
                ) else {
                    continue;
                };
                let down = ao.get("down").and_then(Value::as_bool).unwrap_or(false);
                let parsed = match atype {
                    "key" => ao.get("key").and_then(Value::as_str).map(|key| MacroAction::Key {
                        id: aid.to_string(),
                        key: canonical_key(key),
                        down,
                    }),
                    "mouse" => ao.get("button").and_then(|b| serde_json::from_value::<MacroMouseButton>(b.clone()).ok()).map(|button| MacroAction::Mouse {
                        id: aid.to_string(),
                        button,
                        down,
                    }),
                    "move" => Some(MacroAction::Move {
                        id: aid.to_string(),
                        dx: ao.get("dx").and_then(Value::as_f64).unwrap_or(0.0).round() as i32,
                        dy: ao.get("dy").and_then(Value::as_f64).unwrap_or(0.0).round() as i32,
                    }),
                    "pad" => ao.get("button").and_then(|b| serde_json::from_value::<PadButton>(b.clone()).ok()).map(|button| MacroAction::Pad {
                        id: aid.to_string(),
                        button,
                        key: canonical_key(ao.get("key").and_then(Value::as_str).unwrap_or("")),
                        down,
                    }),
                    "delay" => Some(MacroAction::Delay {
                        id: aid.to_string(),
                        ms: clamp_u32(ao.get("ms").and_then(Value::as_f64).unwrap_or(0.0) as i64, 0, 3_600_000, 0),
                    }),
                    _ => None,
                };
                if let Some(action) = parsed {
                    actions.push(action);
                }
            }
            seqs.push(Sequence {
                id: id.to_string(),
                name: so.get("name").and_then(Value::as_str).unwrap_or("Sequence").to_string(),
                actions,
            });
        }
        if !seqs.is_empty() {
            s.sequences = seqs;
        }
    }

    // Presets.
    if let Some(list) = obj.get("presets").and_then(Value::as_array) {
        let mut presets: Vec<Preset> = Vec::new();
        for item in list {
            let Some(po) = item.as_object() else { continue };
            let (Some(id), Some(seq_id)) = (
                po.get("id").and_then(Value::as_str),
                po.get("sequenceId").and_then(Value::as_str),
            ) else {
                continue;
            };
            let template = base.presets.iter().find(|p| p.id == id);
            let trigger = match po.get("trigger").and_then(Value::as_object) {
                Some(to) => match (
                    to.get("kind").and_then(Value::as_str),
                    to.get("code").and_then(Value::as_str),
                ) {
                    (Some("key"), Some(code)) => PresetTrigger::key(&canonical_key(code)),
                    (Some("mouse"), Some(code)) => PresetTrigger::mouse(code),
                    _ => template.map(|t| t.trigger.clone()).unwrap_or_else(|| PresetTrigger::key("")),
                },
                None => template.map(|t| t.trigger.clone()).unwrap_or_else(|| PresetTrigger::key("")),
            };
            let mut gb = template
                .map(|t| t.game_buttons.clone())
                .unwrap_or_else(|| game_buttons("G", "Left click", "G"));
            if let Some(go) = po.get("gameButtons").and_then(Value::as_object) {
                for layout in LayoutId::ALL {
                    let key = match layout {
                        LayoutId::Keyboard => "keyboard",
                        LayoutId::Playstation => "playstation",
                        LayoutId::Xbox => "xbox",
                        LayoutId::Switch => "switch",
                    };
                    if let Some(src) = go.get(key).and_then(Value::as_object) {
                        let dst = gb.for_layout_mut(layout);
                        for slot in GameSlotId::ALL {
                            let slot_key = match slot {
                                GameSlotId::Edit => "edit",
                                GameSlotId::Select => "select",
                                GameSlotId::Confirm => "confirm",
                            };
                            if let Some(v) = src.get(slot_key).and_then(Value::as_str) {
                                dst.set(slot, v.to_string());
                            }
                        }
                    }
                }
            }
            let playback = match po.get("playback").and_then(Value::as_str) {
                Some("hold") => PlaybackMode::Hold,
                Some("toggle") => PlaybackMode::Toggle,
                _ => PlaybackMode::Tap,
            };
            let name = po.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty());
            presets.push(Preset {
                id: id.to_string(),
                name: name
                    .map(str::to_string)
                    .unwrap_or_else(|| template.map(|t| t.name.clone()).unwrap_or_else(|| "Preset".to_string())),
                enabled: po.get("enabled").and_then(Value::as_bool).unwrap_or(true),
                include_in_playback: po.get("includeInPlayback").and_then(Value::as_bool).unwrap_or(false),
                trigger,
                playback,
                button_hold_ms: clamp_u32(
                    po.get("buttonHoldMs").and_then(Value::as_f64).unwrap_or(5.0).round() as i64,
                    0,
                    500,
                    template.map(|t| t.button_hold_ms).unwrap_or(5),
                ),
                repeat_gap_ms: clamp_u32(
                    po.get("repeatGapMs").and_then(Value::as_f64).unwrap_or(5.0).round() as i64,
                    0,
                    5000,
                    template.map(|t| t.repeat_gap_ms).unwrap_or(5),
                ),
                repeat_count: clamp_u32(
                    po.get("repeatCount").and_then(Value::as_f64).unwrap_or(0.0).round() as i64,
                    0,
                    50,
                    0,
                ),
                confirm_on_release: po.get("confirmOnRelease").and_then(Value::as_bool).unwrap_or(false),
                hold_until_release: po
                    .get("holdUntilRelease")
                    .and_then(Value::as_bool)
                    .unwrap_or_else(|| template.map(|t| t.hold_until_release).unwrap_or(false)),
                sequence_id: seq_id.to_string(),
                game_buttons: gb,
            });
        }
        if !presets.is_empty() {
            s.presets = presets;
        }
    }

    // Upgrade a saved Drag edit preset from the old tap sequence to the hold
    // version: hold the trigger to keep the edit key and left click down, let
    // go to release both. Only touches the exact old default sequence.
    if let Some(p) = s.presets.iter_mut().find(|p| p.id == "p-drag-edit") {
        let seq_id = p.sequence_id.clone();
        let is_legacy = s
            .sequences
            .iter()
            .find(|q| q.id == seq_id)
            .map(|q| q.actions == legacy_drag_edit_actions())
            .unwrap_or(false);
        if is_legacy {
            p.playback = PlaybackMode::Hold;
            p.confirm_on_release = false;
            p.hold_until_release = true;
            if let Some(q) = s.sequences.iter_mut().find(|q| q.id == seq_id) {
                q.actions = drag_edit_actions();
            }
        }
    }

    // Controller bindings.
    if let Some(list) = obj.get("controllerBindings").and_then(Value::as_array) {
        let mut bindings: Vec<ControllerBinding> = Vec::new();
        for b in list {
            let Some(bo) = b.as_object() else { continue };
            let (Some(id), Some(seq_id), Some(button)) = (
                bo.get("id").and_then(Value::as_str),
                bo.get("sequenceId").and_then(Value::as_str),
                bo.get("button").and_then(|v| serde_json::from_value::<PadButton>(v.clone()).ok()),
            ) else {
                continue;
            };
            bindings.push(ControllerBinding {
                id: id.to_string(),
                button,
                name: bo.get("name").and_then(Value::as_str).unwrap_or("Controller macro").to_string(),
                playback: if bo.get("playback").and_then(Value::as_str) == Some("repeat") {
                    ControllerBindingMode::Repeat
                } else {
                    ControllerBindingMode::Once
                },
                repeat_gap_ms: clamp_u32(
                    bo.get("repeatGapMs").and_then(Value::as_f64).unwrap_or(250.0).round() as i64,
                    0,
                    5000,
                    250,
                ),
                sequence_id: seq_id.to_string(),
            });
        }
        s.controller_bindings = bindings;
    }

    // Mouse settings.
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
            raw_button_input: mo.get("rawButtonInput").and_then(Value::as_bool).unwrap_or(true),
            mode: if mo.get("mode").and_then(Value::as_str) == Some("performance") {
                MouseMode::Performance
            } else {
                MouseMode::Macros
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
    s.toggle_hotkey = match obj.get("toggleHotkey").and_then(Value::as_str) {
        Some(v) if v.is_empty() => String::new(),
        Some(v) if crate::keymap::toggle_key_valid(v) => v.to_string(),
        Some(_) => "F9".to_string(),
        None => s.toggle_hotkey.clone(),
    };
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
    s.optimizer = normalize_optimizer_settings(obj.get("optimizer"));
    s.optimizer_pending_restore = normalize_pending_restore(obj.get("optimizerPendingRestore"), OptimizerGameId::Fortnite);
    s.rocket_league_optimizer = normalize_rocket_league_optimizer_settings(obj.get("rocketLeagueOptimizer"));
    s.rocket_league_pending_restore =
        normalize_pending_restore(obj.get("rocketLeaguePendingRestore"), OptimizerGameId::RocketLeague);
    s.optimizer_valorant = normalize_optimizer_settings(obj.get("optimizerValorant"));
    s.optimizer_valorant_pending_restore =
        normalize_pending_restore(obj.get("optimizerValorantPendingRestore"), OptimizerGameId::Valorant);
    s.optimizer_cs2 = normalize_optimizer_settings(obj.get("optimizerCs2"));
    s.optimizer_cs2_pending_restore =
        normalize_pending_restore(obj.get("optimizerCs2PendingRestore"), OptimizerGameId::Cs2);
    s.optimizer_apex = normalize_optimizer_settings(obj.get("optimizerApex"));
    s.optimizer_apex_pending_restore =
        normalize_pending_restore(obj.get("optimizerApexPendingRestore"), OptimizerGameId::Apex);

    // UI state.
    let selected_ok = |id: &str| s.presets.iter().any(|p| p.id == id);
    match obj.get("ui").and_then(Value::as_object) {
        Some(u) => {
            let selected = u
                .get("selectedPresetId")
                .and_then(Value::as_str)
                .filter(|id| selected_ok(id))
                .map(str::to_string)
                .unwrap_or_else(|| s.presets[0].id.clone());
            let bind_tab = u
                .get("bindTab")
                .and_then(|v| serde_json::from_value::<BindTab>(v.clone()).ok())
                .unwrap_or(BindTab::Keyboard);
            let controller_tab = u
                .get("controllerTab")
                .and_then(|v| serde_json::from_value::<BindTab>(v.clone()).ok())
                .unwrap_or(BindTab::Xbox);
            let controller_button = u
                .get("controllerButton")
                .and_then(|v| serde_json::from_value::<PadButton>(v.clone()).ok())
                .unwrap_or(PadButton::A);
            s.ui = UiState {
                selected_preset_id: selected,
                bind_tab,
                controller_tab,
                controller_button,
            };
        }
        None => {
            s.ui = UiState {
                selected_preset_id: s.presets[0].id.clone(),
                bind_tab: BindTab::Keyboard,
                controller_tab: BindTab::Xbox,
                controller_button: PadButton::A,
            };
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_uppercases_lowercase_keys_and_clamps_run_count() {
        let raw = serde_json::json!({
            "presets": [{
                "id": "p-custom", "name": "Mine", "sequenceId": "seq-1",
                "trigger": { "kind": "key", "code": "f" }, "repeatCount": 999
            }],
            "sequences": [{ "id": "seq-1", "name": "Mine", "actions": [
                { "id": "a1", "type": "key", "key": "g", "down": true }
            ] }]
        });
        let s = migrate_state(Some(&raw));
        assert_eq!(s.presets.len(), 1);
        assert_eq!(s.presets[0].trigger, PresetTrigger::key("F"));
        assert_eq!(s.presets[0].repeat_count, 50);
        assert_eq!(
            s.sequences[0].actions,
            vec![MacroAction::Key { id: "a1".into(), key: "G".into(), down: true }]
        );
    }

    #[test]
    fn default_state_has_nine_presets() {
        let s = create_default_state();
        assert_eq!(s.presets.len(), 9);
        assert_eq!(s.sequences.len(), 9);
        assert_eq!(s.presets[0].name, "Double edit");
        assert_eq!(s.presets[0].trigger, PresetTrigger::key("S"));
        assert!(s.presets[0].confirm_on_release);
        assert_eq!(s.presets[8].name, "Pain mantle");
        assert!(!s.presets[8].enabled);
        assert_eq!(s.ui.selected_preset_id, "p-double-edit");
        assert_eq!(s.crosshair.selected_id, "ch-dot-white");
        for p in &s.presets {
            assert!(s.sequences.iter().any(|q| q.id == p.sequence_id));
            assert!(!s.sequences.iter().find(|q| q.id == p.sequence_id).unwrap().actions.is_empty());
        }
    }

    #[test]
    fn state_round_trips_through_json() {
        let s = create_default_state();
        let text = serde_json::to_string(&s).unwrap();
        let back: PersistedState = serde_json::from_str(&text).unwrap();
        assert_eq!(s, back);
        // Field names match the Electron state file.
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["presets"][0]["buttonHoldMs"], 5);
        assert_eq!(v["presets"][0]["includeInPlayback"], true);
        assert_eq!(v["presets"][0]["gameButtons"]["keyboard"]["edit"], "G");
        assert_eq!(v["rocketLeagueOptimizer"]["powerPlan"], false);
        assert_eq!(v["ui"]["bindTab"], "keyboard");
        assert_eq!(v["mouse"]["requestedRateHz"], 1000);
    }

    #[test]
    fn empty_or_bad_input_gives_defaults() {
        assert_eq!(migrate_state(None), create_default_state());
        assert_eq!(migrate_state(Some(&Value::Null)), create_default_state());
        assert_eq!(migrate_state(Some(&serde_json::json!("x"))), create_default_state());
    }

    #[test]
    fn partial_file_merges_over_defaults() {
        let raw = serde_json::json!({
            "profileName": "Nyan",
            "started": true,
            "macrosEnabled": true,
            "mouse": { "deviceName": "G Pro X", "requestedRateHz": 500 },
            "ui": { "selectedPresetId": "p-pick-up", "bindTab": "xbox" },
            "optimizerPendingRestore": { "game": "fortnite", "pid": 77, "name": "FortniteClient-Win64-Shipping.exe", "originalClass": 32, "classChanged": true }
        });
        let s = migrate_state(Some(&raw));
        assert_eq!(s.profile_name, "Nyan");
        assert!(s.started);
        assert!(s.macros_enabled);
        assert_eq!(s.mouse.device_name, "G Pro X");
        assert_eq!(s.mouse.requested_rate_hz, 500);
        assert_eq!(s.ui.selected_preset_id, "p-pick-up");
        assert_eq!(s.ui.bind_tab, BindTab::Xbox);
        assert_eq!(s.presets.len(), 9);
        assert_eq!(s.optimizer_pending_restore.as_ref().unwrap().pid, 77);
    }

    #[test]
    fn new_game_optimizers_default_off_and_migrate() {
        // Old files without the new fields get the new games off.
        let old = migrate_state(Some(&serde_json::json!({ "profileName": "Old" })));
        assert!(!old.optimizer_valorant.enabled);
        assert!(!old.optimizer_cs2.enabled);
        assert!(!old.optimizer_apex.enabled);
        assert!(old.optimizer_valorant_pending_restore.is_none());

        let raw = serde_json::json!({
            "optimizerValorant": { "enabled": true, "priority": "above-normal", "ioMemory": false },
            "optimizerCs2": { "enabled": true },
            "optimizerApex": { "enabled": true, "powerPlan": true },
            "optimizerValorantPendingRestore": {
                "game": "valorant", "pid": 4242, "name": "VALORANT-Win64-Shipping.exe", "originalClass": 32, "classChanged": true
            }
        });
        let s = migrate_state(Some(&raw));
        assert!(s.optimizer_valorant.enabled);
        assert_eq!(s.optimizer_valorant.priority, OptimizerPriority::AboveNormal);
        assert!(!s.optimizer_valorant.io_memory);
        assert!(s.optimizer_cs2.enabled);
        assert!(s.optimizer_apex.enabled);
        let rec = s.optimizer_valorant_pending_restore.as_ref().unwrap();
        assert_eq!(rec.pid, 4242);
        assert_eq!(rec.game, Some(OptimizerGameId::Valorant));
        // The shared helper returns the same switches in the shared shape.
        assert!(s.optimizer_for(OptimizerGameId::Cs2).enabled);
    }

    #[test]
    fn bad_selected_preset_falls_back() {
        let raw = serde_json::json!({ "presets": [], "ui": { "selectedPresetId": "nope" } });
        let s = migrate_state(Some(&raw));
        assert_eq!(s.presets.len(), 9);
        assert_eq!(s.ui.selected_preset_id, "p-double-edit");
    }

    #[test]
    fn electron_style_preset_file_loads() {
        let raw = serde_json::json!({
            "presets": [{
                "id": "p-custom", "name": "My edit", "enabled": true, "includeInPlayback": true,
                "trigger": { "kind": "mouse", "code": "Mouse4" }, "playback": "toggle",
                "buttonHoldMs": 10, "repeatGapMs": 40, "confirmOnRelease": false, "sequenceId": "seq-1",
                "gameButtons": { "keyboard": { "edit": "E", "select": "Q", "confirm": "F" } }
            }],
            "sequences": [{ "id": "seq-1", "name": "My edit", "actions": [
                { "id": "a1", "type": "key", "key": "G", "down": true },
                { "id": "a2", "type": "delay", "ms": 25 },
                { "id": "a3", "type": "move", "dx": 12, "dy": -4 },
                { "id": "a4", "type": "bad" }
            ]}],
            "controllerBindings": [{ "id": "cb-1", "button": "y", "name": "Build", "playback": "repeat", "repeatGapMs": 300, "sequenceId": "seq-1" }],
            "crosshair": { "enabled": true, "selectedId": "ch-plus-green", "custom": { "dotSize": 999 }, "preview": "bright" }
        });
        let s = migrate_state(Some(&raw));
        assert_eq!(s.presets.len(), 1);
        assert_eq!(s.presets[0].name, "My edit");
        assert_eq!(s.presets[0].trigger, PresetTrigger::mouse("Mouse4"));
        assert_eq!(s.presets[0].playback, PlaybackMode::Toggle);
        assert_eq!(s.presets[0].game_buttons.xbox.edit, "X"); // template default for a new preset id
        assert_eq!(s.presets[0].game_buttons.keyboard.edit, "E");
        assert_eq!(s.sequences[0].actions.len(), 3);
        assert_eq!(s.controller_bindings.len(), 1);
        assert_eq!(s.controller_bindings[0].playback, ControllerBindingMode::Repeat);
        assert!(s.crosshair.enabled);
        assert_eq!(s.crosshair.selected_id, "ch-plus-green");
        assert_eq!(s.crosshair.preview, CrosshairPreviewMode::Bright);
        assert_eq!(s.crosshair.custom.dot_size, 20.0); // clamped
    }

    #[test]
    fn drag_edit_is_a_hold_preset() {
        let s = create_default_state();
        let p = s.presets.iter().find(|p| p.id == "p-drag-edit").unwrap();
        assert_eq!(p.name, "Drag edit");
        assert_eq!(p.trigger, PresetTrigger::key("T"));
        assert_eq!(p.playback, PlaybackMode::Hold);
        assert!(p.hold_until_release);
        assert!(!p.confirm_on_release);
        let q = s.sequences.iter().find(|q| q.id == p.sequence_id).unwrap();
        // Only presses: edit key down, then left mouse down. No release steps.
        assert_eq!(q.actions.len(), 3);
        assert_eq!(q.actions[0], k("dr-1", "G", true));
        assert_eq!(q.actions[1], d("dr-2", 20));
        assert_eq!(q.actions[2], m("dr-3", MacroMouseButton::Left, true));
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["holdUntilRelease"], true);
        assert_eq!(v["playback"], "hold");
    }

    #[test]
    fn saved_old_drag_edit_upgrades_to_hold() {
        let mut old = create_default_state();
        let drag = old.presets.iter_mut().find(|p| p.id == "p-drag-edit").unwrap();
        drag.playback = PlaybackMode::Tap;
        drag.confirm_on_release = false;
        drag.hold_until_release = false;
        let seq_id = drag.sequence_id.clone();
        let seq = old.sequences.iter_mut().find(|q| q.id == seq_id).unwrap();
        seq.actions = legacy_drag_edit_actions();
        let raw = serde_json::to_value(&old).unwrap();
        let s = migrate_state(Some(&raw));
        let p = s.presets.iter().find(|p| p.id == "p-drag-edit").unwrap();
        assert_eq!(p.playback, PlaybackMode::Hold);
        assert!(p.hold_until_release);
        assert!(!p.confirm_on_release);
        let q = s.sequences.iter().find(|q| q.id == p.sequence_id).unwrap();
        assert_eq!(q.actions, drag_edit_actions());
    }

    #[test]
    fn customized_drag_edit_is_not_overwritten() {
        let mut old = create_default_state();
        let drag = old.presets.iter_mut().find(|p| p.id == "p-drag-edit").unwrap();
        drag.playback = PlaybackMode::Tap;
        drag.hold_until_release = false;
        let seq_id = drag.sequence_id.clone();
        let seq = old.sequences.iter_mut().find(|q| q.id == seq_id).unwrap();
        seq.actions = vec![k("x-1", "E", true), d("x-2", 30), k("x-3", "E", false)];
        let raw = serde_json::to_value(&old).unwrap();
        let s = migrate_state(Some(&raw));
        let p = s.presets.iter().find(|p| p.id == "p-drag-edit").unwrap();
        assert_eq!(p.playback, PlaybackMode::Tap);
        assert!(!p.hold_until_release);
        let q = s.sequences.iter().find(|q| q.id == p.sequence_id).unwrap();
        assert_eq!(q.actions.len(), 3);
        assert_eq!(q.actions[0], k("x-1", "E", true));
    }

    #[test]
    fn create_preset_uses_unique_names() {
        let mut s = create_default_state();
        let (p, q) = create_preset(&s);
        assert_eq!(p.name, "New preset");
        assert!(q.actions.is_empty());
        s.presets.push(p);
        let (p2, _) = create_preset(&s);
        assert_eq!(p2.name, "New preset 2");
    }
}
