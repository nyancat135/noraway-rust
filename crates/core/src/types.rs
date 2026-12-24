//! Data model for Noraway. Field names match the Electron state file
//! (`%APPDATA%\Noraway\noraway-state.json`), so saved settings keep working
//! and the two apps can read the same file.

use serde::{Deserialize, Serialize};

// ---------- controller tabs and buttons ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PadTab {
    Playstation,
    #[default]
    Xbox,
    Switch,
    All,
}

impl PadTab {
    pub const ALL: [PadTab; 4] = [PadTab::Playstation, PadTab::Xbox, PadTab::Switch, PadTab::All];

    pub fn label(self) -> &'static str {
        match self {
            PadTab::Playstation => "PlayStation",
            PadTab::Xbox => "Xbox",
            PadTab::Switch => "Switch",
            PadTab::All => "All",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PadButton {
    #[default]
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    Back,
    Start,
    Ls,
    Rs,
    Up,
    Down,
    Left,
    Right,
}

impl PadButton {
    pub const ALL: [PadButton; 16] = [
        PadButton::A,
        PadButton::B,
        PadButton::X,
        PadButton::Y,
        PadButton::Lb,
        PadButton::Rb,
        PadButton::Lt,
        PadButton::Rt,
        PadButton::Back,
        PadButton::Start,
        PadButton::Ls,
        PadButton::Rs,
        PadButton::Up,
        PadButton::Down,
        PadButton::Left,
        PadButton::Right,
    ];

    pub fn key(self) -> &'static str {
        match self {
            PadButton::A => "a",
            PadButton::B => "b",
            PadButton::X => "x",
            PadButton::Y => "y",
            PadButton::Lb => "lb",
            PadButton::Rb => "rb",
            PadButton::Lt => "lt",
            PadButton::Rt => "rt",
            PadButton::Back => "back",
            PadButton::Start => "start",
            PadButton::Ls => "ls",
            PadButton::Rs => "rs",
            PadButton::Up => "up",
            PadButton::Down => "down",
            PadButton::Left => "left",
            PadButton::Right => "right",
        }
    }

    pub fn from_key(key: &str) -> Option<PadButton> {
        PadButton::ALL.into_iter().find(|b| b.key() == key)
    }
}

// ---------- crosshair ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum CrosshairShape {
    Dot,
    #[default]
    Plus,
    Cross,
    T,
    Circle,
    CircleDot,
    Chevron,
    Brackets,
    Triangle,
    X,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrosshairConfig {
    pub shape: CrosshairShape,
    pub dot: bool,
    pub dot_size: f32,
    pub arm_top: f32,
    pub arm_bottom: f32,
    pub arm_left: f32,
    pub arm_right: f32,
    pub thickness: f32,
    pub gap: f32,
    pub outline: bool,
    pub outline_thickness: f32,
    pub color: String,
    pub opacity: f32,
    pub rotation: f32,
    pub scale: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrosshairPreset {
    pub id: String,
    pub name: String,
    pub config: CrosshairConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CrosshairPreviewMode {
    #[default]
    Game,
    Dark,
    Bright,
}

impl CrosshairPreviewMode {
    pub const ALL: [CrosshairPreviewMode; 3] = [
        CrosshairPreviewMode::Game,
        CrosshairPreviewMode::Dark,
        CrosshairPreviewMode::Bright,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CrosshairPreviewMode::Game => "Game scene",
            CrosshairPreviewMode::Dark => "Dark",
            CrosshairPreviewMode::Bright => "Bright",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrosshairState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub selected_id: String,
    pub custom: CrosshairConfig,
    #[serde(default)]
    pub preview: CrosshairPreviewMode,
    /// Which screen shows the overlay: 0 = primary screen, 1 = second screen, ...
    #[serde(default)]
    pub overlay_monitor: u32,
    /// Key that hides or shows the overlay in game (empty = off).
    #[serde(default = "default_overlay_hotkey")]
    pub overlay_hotkey: String,
}

fn default_overlay_hotkey() -> String {
    "F8".to_string()
}

// ---------- mouse ----------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MouseSettings {
    pub device_name: String,
    pub requested_rate_hz: u32,
}

// ---------- optimizer ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum OptimizerPriority {
    #[default]
    High,
    AboveNormal,
}

impl OptimizerPriority {
    pub fn label(self) -> &'static str {
        match self {
            OptimizerPriority::High => "High",
            OptimizerPriority::AboveNormal => "Above normal",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameOptimizerSettings {
    pub enabled: bool,
    pub priority: OptimizerPriority,
    pub io_memory: bool,
    pub lower_noraway: bool,
    /// Also switch Windows to the High performance power plan while the game runs.
    pub power_plan: bool,
}

impl Default for GameOptimizerSettings {
    /// A game with no saved settings is optimized while it runs.
    fn default() -> Self {
        Self {
            enabled: true,
            priority: OptimizerPriority::High,
            io_memory: true,
            lower_noraway: true,
            power_plan: false,
        }
    }
}

impl GameOptimizerSettings {
    /// The default values with the optimizer switched off.
    pub fn off() -> Self {
        Self {
            enabled: false,
            ..Self::default()
        }
    }
}

/// One game shown on the Optimizer screen: a catalog game or one found installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameInfo {
    pub key: String,
    pub name: String,
    /// Common games are listed first.
    pub common: bool,
    /// True for a built-in catalog game.
    pub builtin: bool,
    /// True for a game added by hand on the Optimizer screen.
    pub manual: bool,
    /// Where the game was found on this PC (for example "Steam"). None = not found.
    pub installed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OptimizerPendingRestore {
    #[serde(default)]
    pub game: Option<String>,
    pub pid: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub original_class: u32,
    #[serde(default)]
    pub class_changed: bool,
    #[serde(default)]
    pub io_changed: bool,
    #[serde(default)]
    pub original_io: i64,
    #[serde(default)]
    pub memory_changed: bool,
    #[serde(default)]
    pub original_memory: i64,
    #[serde(default)]
    pub power_plan_changed: bool,
    #[serde(default)]
    pub original_power_plan: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OptimizerPhase {
    #[default]
    Off,
    Watching,
    Active,
    Error,
}

/// Live values of the game process while the optimizer is active.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct OptimizerGame {
    pub pid: u32,
    pub name: String,
    pub priority_class: u32,
    pub priority: String,
    pub original_priority: String,
    pub boosted: bool,
    pub thread_changed: bool,
    pub io_now: Option<i64>,
    pub io_changed: bool,
    pub memory_now: Option<i64>,
    pub memory_changed: bool,
    pub lowered_own: bool,
    pub plan_changed: bool,
    pub original_plan: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct OptimizerPowerPlanStatus {
    pub wanted: bool,
    pub switched: bool,
    pub current: String,
    pub original: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OptimizerActionItem {
    pub label: String,
    pub done: bool,
}

/// What the Optimizer screen shows for one game.
#[derive(Clone, Debug, PartialEq)]
pub struct OptimizerStatus {
    pub game_key: String,
    pub game_name: String,
    pub phase: OptimizerPhase,
    pub enabled: bool,
    pub active: bool,
    pub game: Option<OptimizerGame>,
    pub target_priority: String,
    pub target_class: u32,
    pub noraway_priority: String,
    pub actions: Vec<OptimizerActionItem>,
    pub admin_required: bool,
    pub error_code: Option<u32>,
    pub power_plan_supported: bool,
    pub power_plan: Option<OptimizerPowerPlanStatus>,
    pub note: String,
}

// ---------- UI state ----------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiState {
    pub controller_tab: PadTab,
    pub controller_button: PadButton,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            controller_tab: PadTab::Xbox,
            controller_button: PadButton::A,
        }
    }
}

/// Tray icon and Windows start-up settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TraySettings {
    /// The window close button hides Noraway to the tray instead of quitting.
    pub close_to_tray: bool,
    /// Start Noraway hidden in the tray.
    pub start_minimized: bool,
    /// Start Noraway with Windows (one value in the user's Run key).
    pub start_with_windows: bool,
}

/// When Noraway asks GitHub Releases for a new version by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UpdateCheckMode {
    /// Once when the app starts.
    #[default]
    Launch,
    /// At most once every 7 days.
    Weekly,
    /// Only when the user presses Check for updates.
    Off,
}

impl UpdateCheckMode {
    pub const ALL: [UpdateCheckMode; 3] = [UpdateCheckMode::Launch, UpdateCheckMode::Weekly, UpdateCheckMode::Off];

    pub fn id(self) -> &'static str {
        match self {
            UpdateCheckMode::Launch => "launch",
            UpdateCheckMode::Weekly => "weekly",
            UpdateCheckMode::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UpdateCheckMode::Launch => "On launch",
            UpdateCheckMode::Weekly => "Weekly",
            UpdateCheckMode::Off => "Off",
        }
    }

    pub fn from_id(text: &str) -> Option<Self> {
        match text {
            "launch" => Some(UpdateCheckMode::Launch),
            "weekly" => Some(UpdateCheckMode::Weekly),
            "off" => Some(UpdateCheckMode::Off),
            _ => None,
        }
    }
}

// ---------- the saved state file ----------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistedState {
    pub version: u32,
    pub profile_name: String,
    /// false = the start screen is showing
    pub started: bool,
    pub mouse: MouseSettings,
    pub crosshair: CrosshairState,
    /// true = the user pressed Optimize (app-side speed profile is on)
    pub optimize: bool,
    /// Per-game optimizer switches, keyed by game key. A game with no entry
    /// uses the default: optimized while it runs.
    pub optimizer_games: std::collections::BTreeMap<String, GameOptimizerSettings>,
    /// Crash-recovery records for active boosts, keyed by game key.
    pub optimizer_pending: std::collections::BTreeMap<String, OptimizerPendingRestore>,
    /// Games added by hand on the Optimizer screen (name, exe and folder).
    pub manual_games: Vec<crate::games::ManualGame>,
    pub ui: UiState,
    /// UI colour style and the animation switch.
    pub theme: crate::theme::ThemeState,
    /// Named game profiles: saved sets of crosshair and optimizer settings.
    pub profiles: Vec<crate::profiles::Profile>,
    /// The profile loaded or saved most recently (empty when none).
    pub active_profile_id: String,
    /// Tray icon and Windows start-up settings.
    pub tray: TraySettings,
    /// Load the profile mapped to a game when that game starts (Windows).
    pub auto_profiles: bool,
    /// Optimizer game key -> saved profile id. No entry = the game is not mapped.
    pub game_profiles: std::collections::BTreeMap<String, String>,
    /// Session log: time in each game, optimizer time, boosts and peak rate.
    pub session_log: Vec<crate::session::GameSession>,
    /// True after the first-run tour was finished or skipped.
    pub first_run_tour_done: bool,
    /// When the app checks GitHub Releases by itself.
    pub update_check: UpdateCheckMode,
    /// Unix time (seconds) of the last finished update check; 0 = never.
    pub last_update_check_unix: u64,
}

impl Default for PersistedState {
    fn default() -> Self {
        crate::defaults::create_default_state()
    }
}

impl PersistedState {
    /// Live optimizer switches for one game. A game with no saved entry gets
    /// the default: the optimizer is on for it.
    pub fn optimizer_for(&self, game: &str) -> GameOptimizerSettings {
        self.optimizer_games.get(game).cloned().unwrap_or_default()
    }

    /// Store optimizer switches for one game.
    pub fn set_optimizer_for(&mut self, game: &str, g: GameOptimizerSettings) {
        if crate::games::valid_key(game) {
            self.optimizer_games.insert(game.to_string(), g);
        }
    }

    /// Pending crash-recovery record for one game (only when a PID is set).
    pub fn pending_restore_for(&self, game: &str) -> Option<OptimizerPendingRestore> {
        self.optimizer_pending.get(game).filter(|r| r.pid > 0).cloned()
    }

    /// Store or clear the pending crash-recovery record for one game.
    pub fn set_pending_restore_for(&mut self, game: &str, rec: Option<OptimizerPendingRestore>) {
        if !crate::games::valid_key(game) {
            return;
        }
        match rec {
            Some(r) if r.pid > 0 => {
                self.optimizer_pending.insert(game.to_string(), r);
            }
            _ => {
                self.optimizer_pending.remove(game);
            }
        }
    }
}

// ---------- live monitor ----------

#[derive(Clone, Debug, PartialEq, Default)]
pub struct RateStat {
    pub rate: f32,
    pub avg_gap_ms: Option<f64>,
    pub peak: u32,
    pub total: u64,
    pub last_event_at: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InputDevice {
    pub index: usize,
    pub kind: DeviceKind,
    pub name: String,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    Mouse,
    Keyboard,
    Other,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            DeviceKind::Mouse => "MOUSE",
            DeviceKind::Keyboard => "KEYBOARD",
            DeviceKind::Other => "OTHER",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeedStatus {
    pub optimized: bool,
    pub applied: bool,
    pub timer_period_ms: Option<u32>,
    pub timer_resolution_ms: Option<f32>,
    pub priority: String,
    pub filter_ms: u32,
    pub note: String,
}

impl Default for SpeedStatus {
    fn default() -> Self {
        Self {
            optimized: false,
            applied: false,
            timer_period_ms: None,
            timer_resolution_ms: None,
            priority: "Normal".to_string(),
            filter_ms: crate::types::FILTER_SAVED_MS,
            note: String::new(),
        }
    }
}

pub const REPORT_RATES: [u32; 4] = [1000, 500, 250, 125];
pub const SAMPLING_TARGET_OPTIMIZED: u32 = 2000;
pub const FILTER_SAVED_MS: u32 = 12;
pub const FILTER_OPTIMIZED_MS: u32 = 0;
