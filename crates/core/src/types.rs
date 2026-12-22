//! Data model for Noraway. Field names match the Electron state file
//! (`%APPDATA%\Noraway\noraway-state.json`), so saved settings keep working
//! and the two apps can read the same file.

use serde::{Deserialize, Serialize};

// ---------- layouts and tabs ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutId {
    Keyboard,
    Playstation,
    Xbox,
    Switch,
}

impl LayoutId {
    pub const ALL: [LayoutId; 4] = [
        LayoutId::Keyboard,
        LayoutId::Playstation,
        LayoutId::Xbox,
        LayoutId::Switch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LayoutId::Keyboard => "Keyboard",
            LayoutId::Playstation => "PlayStation",
            LayoutId::Xbox => "Xbox",
            LayoutId::Switch => "Switch",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BindTab {
    #[default]
    Keyboard,
    Playstation,
    Xbox,
    Switch,
    All,
}

impl BindTab {
    pub const ALL: [BindTab; 5] = [
        BindTab::Keyboard,
        BindTab::Playstation,
        BindTab::Xbox,
        BindTab::Switch,
        BindTab::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BindTab::Keyboard => "Keyboard",
            BindTab::Playstation => "PlayStation",
            BindTab::Xbox => "Xbox",
            BindTab::Switch => "Switch",
            BindTab::All => "All binds",
        }
    }

    pub fn layout(self) -> Option<LayoutId> {
        match self {
            BindTab::Keyboard => Some(LayoutId::Keyboard),
            BindTab::Playstation => Some(LayoutId::Playstation),
            BindTab::Xbox => Some(LayoutId::Xbox),
            BindTab::Switch => Some(LayoutId::Switch),
            BindTab::All => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameSlotId {
    Edit,
    Select,
    Confirm,
}

impl GameSlotId {
    pub const ALL: [GameSlotId; 3] = [GameSlotId::Edit, GameSlotId::Select, GameSlotId::Confirm];

    pub fn label(self) -> &'static str {
        match self {
            GameSlotId::Edit => "EDIT",
            GameSlotId::Select => "SELECT",
            GameSlotId::Confirm => "CONFIRM",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct SlotButtons {
    pub edit: String,
    pub select: String,
    pub confirm: String,
}

impl SlotButtons {
    pub fn new(edit: &str, select: &str, confirm: &str) -> Self {
        Self {
            edit: edit.to_string(),
            select: select.to_string(),
            confirm: confirm.to_string(),
        }
    }

    pub fn get(&self, slot: GameSlotId) -> &str {
        match slot {
            GameSlotId::Edit => &self.edit,
            GameSlotId::Select => &self.select,
            GameSlotId::Confirm => &self.confirm,
        }
    }

    pub fn set(&mut self, slot: GameSlotId, value: String) {
        match slot {
            GameSlotId::Edit => self.edit = value,
            GameSlotId::Select => self.select = value,
            GameSlotId::Confirm => self.confirm = value,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameButtons {
    pub keyboard: SlotButtons,
    pub playstation: SlotButtons,
    pub xbox: SlotButtons,
    pub switch: SlotButtons,
}

impl GameButtons {
    pub fn for_layout(&self, layout: LayoutId) -> &SlotButtons {
        match layout {
            LayoutId::Keyboard => &self.keyboard,
            LayoutId::Playstation => &self.playstation,
            LayoutId::Xbox => &self.xbox,
            LayoutId::Switch => &self.switch,
        }
    }

    pub fn for_layout_mut(&mut self, layout: LayoutId) -> &mut SlotButtons {
        match layout {
            LayoutId::Keyboard => &mut self.keyboard,
            LayoutId::Playstation => &mut self.playstation,
            LayoutId::Xbox => &mut self.xbox,
            LayoutId::Switch => &mut self.switch,
        }
    }
}

// ---------- macro actions ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MacroMouseButton {
    #[default]
    Left,
    Right,
    Middle,
    X1,
    X2,
    WheelUp,
    WheelDown,
}

impl MacroMouseButton {
    pub const ALL: [MacroMouseButton; 7] = [
        MacroMouseButton::Left,
        MacroMouseButton::Right,
        MacroMouseButton::Middle,
        MacroMouseButton::X1,
        MacroMouseButton::X2,
        MacroMouseButton::WheelUp,
        MacroMouseButton::WheelDown,
    ];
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum MacroAction {
    Key {
        id: String,
        key: String,
        down: bool,
    },
    Mouse {
        id: String,
        button: MacroMouseButton,
        down: bool,
    },
    Move {
        id: String,
        dx: i32,
        dy: i32,
    },
    Pad {
        id: String,
        button: PadButton,
        #[serde(default)]
        key: String,
        down: bool,
    },
    Delay {
        id: String,
        ms: u32,
    },
}

impl MacroAction {
    pub fn id(&self) -> &str {
        match self {
            MacroAction::Key { id, .. }
            | MacroAction::Mouse { id, .. }
            | MacroAction::Move { id, .. }
            | MacroAction::Pad { id, .. }
            | MacroAction::Delay { id, .. } => id,
        }
    }

    pub fn is_delay(&self) -> bool {
        matches!(self, MacroAction::Delay { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Sequence {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub actions: Vec<MacroAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackMode {
    #[default]
    Tap,
    Hold,
    Toggle,
}

impl PlaybackMode {
    pub const ALL: [PlaybackMode; 3] = [PlaybackMode::Tap, PlaybackMode::Hold, PlaybackMode::Toggle];

    pub fn label(self) -> &'static str {
        match self {
            PlaybackMode::Tap => "Tap",
            PlaybackMode::Hold => "Hold",
            PlaybackMode::Toggle => "Toggle",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            PlaybackMode::Tap => {
                "Tap: runs one time per press. With Confirm on release it runs when you let go."
            }
            PlaybackMode::Hold => {
                "Hold: repeats while you hold the trigger. With Hold until release, keys stay down while you hold and go up when you let go."
            }
            PlaybackMode::Toggle => "Toggle: press to start repeating, press again to stop.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TriggerKind {
    #[default]
    Key,
    Mouse,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct PresetTrigger {
    #[serde(default)]
    pub kind: TriggerKind,
    #[serde(default)]
    pub code: String,
}

impl PresetTrigger {
    pub fn key(code: &str) -> Self {
        Self {
            kind: TriggerKind::Key,
            code: code.to_string(),
        }
    }

    pub fn mouse(code: &str) -> Self {
        Self {
            kind: TriggerKind::Mouse,
            code: code.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub include_in_playback: bool,
    #[serde(default)]
    pub trigger: PresetTrigger,
    #[serde(default)]
    pub playback: PlaybackMode,
    #[serde(default = "five")]
    pub button_hold_ms: u32,
    #[serde(default = "five")]
    pub repeat_gap_ms: u32,
    /// How many times a Tap preset runs for one trigger press. 0 or 1 = once.
    #[serde(default)]
    pub repeat_count: u32,
    #[serde(default)]
    pub confirm_on_release: bool,
    /// Hold mode that keeps keys down while the trigger is held.
    /// Press = run the sequence and keep every pressed key down.
    /// Release = send the matching releases in reverse order and stop.
    #[serde(default)]
    pub hold_until_release: bool,
    pub sequence_id: String,
    #[serde(default)]
    pub game_buttons: GameButtons,
}

fn yes() -> bool {
    true
}
fn five() -> u32 {
    5
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ControllerBindingMode {
    #[default]
    Once,
    Repeat,
}

impl ControllerBindingMode {
    pub fn label(self) -> &'static str {
        match self {
            ControllerBindingMode::Once => "Once",
            ControllerBindingMode::Repeat => "Repeat",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerBinding {
    pub id: String,
    pub button: PadButton,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub playback: ControllerBindingMode,
    #[serde(default)]
    pub repeat_gap_ms: u32,
    pub sequence_id: String,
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
}

// ---------- mouse ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MouseMode {
    Performance,
    #[default]
    Macros,
}

impl MouseMode {
    pub fn label(self) -> &'static str {
        match self {
            MouseMode::Performance => "Performance",
            MouseMode::Macros => "Macros",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MouseSettings {
    pub device_name: String,
    pub requested_rate_hz: u32,
    pub raw_button_input: bool,
    #[serde(default)]
    pub mode: MouseMode,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OptimizerGameId {
    Fortnite,
    RocketLeague,
    Valorant,
    Cs2,
    Apex,
}

impl OptimizerGameId {
    pub const ALL: [OptimizerGameId; 5] = [
        OptimizerGameId::Fortnite,
        OptimizerGameId::RocketLeague,
        OptimizerGameId::Valorant,
        OptimizerGameId::Cs2,
        OptimizerGameId::Apex,
    ];

    pub fn index(self) -> usize {
        match self {
            OptimizerGameId::Fortnite => 0,
            OptimizerGameId::RocketLeague => 1,
            OptimizerGameId::Valorant => 2,
            OptimizerGameId::Cs2 => 3,
            OptimizerGameId::Apex => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OptimizerGameId::Fortnite => "Fortnite",
            OptimizerGameId::RocketLeague => "Rocket League",
            OptimizerGameId::Valorant => "Valorant",
            OptimizerGameId::Cs2 => "CS2",
            OptimizerGameId::Apex => "Apex",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FortniteOptimizerSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub priority: OptimizerPriority,
    #[serde(default = "yes")]
    pub io_memory: bool,
    #[serde(default = "yes")]
    pub lower_noraway: bool,
}

impl Default for FortniteOptimizerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            priority: OptimizerPriority::High,
            io_memory: true,
            lower_noraway: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RocketLeagueOptimizerSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub priority: OptimizerPriority,
    #[serde(default = "yes")]
    pub io_memory: bool,
    #[serde(default = "yes")]
    pub lower_noraway: bool,
    #[serde(default)]
    pub power_plan: bool,
}

impl Default for RocketLeagueOptimizerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            priority: OptimizerPriority::High,
            io_memory: true,
            lower_noraway: true,
            power_plan: false,
        }
    }
}

/// Settings of one game in a shape both games can share (`power_plan` is Rocket League only).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct GameOptimizerSettings {
    pub enabled: bool,
    pub priority: OptimizerPriority,
    pub io_memory: bool,
    pub lower_noraway: bool,
    pub power_plan: bool,
}

impl From<&FortniteOptimizerSettings> for GameOptimizerSettings {
    fn from(s: &FortniteOptimizerSettings) -> Self {
        Self {
            enabled: s.enabled,
            priority: s.priority,
            io_memory: s.io_memory,
            lower_noraway: s.lower_noraway,
            power_plan: false,
        }
    }
}

impl From<&RocketLeagueOptimizerSettings> for GameOptimizerSettings {
    fn from(s: &RocketLeagueOptimizerSettings) -> Self {
        Self {
            enabled: s.enabled,
            priority: s.priority,
            io_memory: s.io_memory,
            lower_noraway: s.lower_noraway,
            power_plan: s.power_plan,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OptimizerPendingRestore {
    #[serde(default)]
    pub game: Option<OptimizerGameId>,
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
    pub game_id: OptimizerGameId,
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
#[serde(rename_all = "camelCase")]
pub struct UiState {
    pub selected_preset_id: String,
    #[serde(default)]
    pub bind_tab: BindTab,
    #[serde(default = "xbox_tab")]
    pub controller_tab: BindTab,
    #[serde(default)]
    pub controller_button: PadButton,
}

fn xbox_tab() -> BindTab {
    BindTab::Xbox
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
    pub macros_enabled: bool,
    pub presets: Vec<Preset>,
    pub sequences: Vec<Sequence>,
    pub controller_bindings: Vec<ControllerBinding>,
    pub mouse: MouseSettings,
    pub crosshair: CrosshairState,
    /// true = the user pressed Optimize (app-side speed profile is on)
    pub optimize: bool,
    pub optimizer: FortniteOptimizerSettings,
    /// Set while a Fortnite boost is active; restored on the next start after a crash
    pub optimizer_pending_restore: Option<OptimizerPendingRestore>,
    pub rocket_league_optimizer: RocketLeagueOptimizerSettings,
    /// Set while a Rocket League boost is active; restored on the next start after a crash
    pub rocket_league_pending_restore: Option<OptimizerPendingRestore>,
    /// Priority-only cards for the newer games (same shape as Fortnite: no power plan).
    pub optimizer_valorant: FortniteOptimizerSettings,
    pub optimizer_valorant_pending_restore: Option<OptimizerPendingRestore>,
    pub optimizer_cs2: FortniteOptimizerSettings,
    pub optimizer_cs2_pending_restore: Option<OptimizerPendingRestore>,
    pub optimizer_apex: FortniteOptimizerSettings,
    pub optimizer_apex_pending_restore: Option<OptimizerPendingRestore>,
    pub ui: UiState,
    /// UI colour style and the animation switch.
    pub theme: crate::theme::ThemeState,
    /// Named game profiles: saved sets of macros, crosshair and optimizer settings.
    pub profiles: Vec<crate::profiles::Profile>,
    /// The profile loaded or saved most recently (empty when none).
    pub active_profile_id: String,
    /// Tray icon and Windows start-up settings.
    pub tray: TraySettings,
    /// Key that turns macros on and off (empty = no toggle key). F10 always stops all macros.
    pub toggle_hotkey: String,
    /// True after the first-run tour was finished or skipped.
    pub first_run_tour_done: bool,
    /// When the app checks GitHub Releases by itself.
    pub update_check: UpdateCheckMode,
    /// Unix time (seconds) of the last finished update check; 0 = never.
    pub last_update_check_unix: u64,
}

impl Default for PersistedState {
    fn default() -> Self {
        crate::presets::create_default_state()
    }
}

impl PersistedState {
    /// The live optimizer switches for one game, in the shape all games share.
    pub fn optimizer_for(&self, game: OptimizerGameId) -> GameOptimizerSettings {
        match game {
            OptimizerGameId::Fortnite => GameOptimizerSettings::from(&self.optimizer),
            OptimizerGameId::RocketLeague => GameOptimizerSettings::from(&self.rocket_league_optimizer),
            OptimizerGameId::Valorant => GameOptimizerSettings::from(&self.optimizer_valorant),
            OptimizerGameId::Cs2 => GameOptimizerSettings::from(&self.optimizer_cs2),
            OptimizerGameId::Apex => GameOptimizerSettings::from(&self.optimizer_apex),
        }
    }

    /// Write optimizer switches back for one game. Only Rocket League keeps the
    /// power plan flag; the other games are priority-only.
    pub fn set_optimizer_for(&mut self, game: OptimizerGameId, g: GameOptimizerSettings) {
        match game {
            OptimizerGameId::Fortnite => {
                self.optimizer = FortniteOptimizerSettings {
                    enabled: g.enabled,
                    priority: g.priority,
                    io_memory: g.io_memory,
                    lower_noraway: g.lower_noraway,
                };
            }
            OptimizerGameId::RocketLeague => {
                self.rocket_league_optimizer = RocketLeagueOptimizerSettings {
                    enabled: g.enabled,
                    priority: g.priority,
                    io_memory: g.io_memory,
                    lower_noraway: g.lower_noraway,
                    power_plan: g.power_plan,
                };
            }
            OptimizerGameId::Valorant => {
                self.optimizer_valorant = FortniteOptimizerSettings {
                    enabled: g.enabled,
                    priority: g.priority,
                    io_memory: g.io_memory,
                    lower_noraway: g.lower_noraway,
                };
            }
            OptimizerGameId::Cs2 => {
                self.optimizer_cs2 = FortniteOptimizerSettings {
                    enabled: g.enabled,
                    priority: g.priority,
                    io_memory: g.io_memory,
                    lower_noraway: g.lower_noraway,
                };
            }
            OptimizerGameId::Apex => {
                self.optimizer_apex = FortniteOptimizerSettings {
                    enabled: g.enabled,
                    priority: g.priority,
                    io_memory: g.io_memory,
                    lower_noraway: g.lower_noraway,
                };
            }
        }
    }

    /// Pending crash-recovery record for one game (only when a PID is set).
    pub fn pending_restore_for(&self, game: OptimizerGameId) -> Option<OptimizerPendingRestore> {
        let rec = match game {
            OptimizerGameId::Fortnite => self.optimizer_pending_restore.clone(),
            OptimizerGameId::RocketLeague => self.rocket_league_pending_restore.clone(),
            OptimizerGameId::Valorant => self.optimizer_valorant_pending_restore.clone(),
            OptimizerGameId::Cs2 => self.optimizer_cs2_pending_restore.clone(),
            OptimizerGameId::Apex => self.optimizer_apex_pending_restore.clone(),
        };
        rec.filter(|r| r.pid > 0)
    }

    /// Store or clear the pending crash-recovery record for one game.
    pub fn set_pending_restore_for(&mut self, game: OptimizerGameId, rec: Option<OptimizerPendingRestore>) {
        match game {
            OptimizerGameId::Fortnite => self.optimizer_pending_restore = rec,
            OptimizerGameId::RocketLeague => self.rocket_league_pending_restore = rec,
            OptimizerGameId::Valorant => self.optimizer_valorant_pending_restore = rec,
            OptimizerGameId::Cs2 => self.optimizer_cs2_pending_restore = rec,
            OptimizerGameId::Apex => self.optimizer_apex_pending_restore = rec,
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
