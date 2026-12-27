//! The main GPUI view: window layout, header, start screen, input handling,
//! the poll loop and shared helpers for every screen.

pub mod account;
pub mod appearance;
pub mod controls;
pub mod crosshair_screen;
pub mod extras;
pub mod mouse;
pub mod optimizer_screen;
pub mod render;
pub mod speed;
pub mod theme;
pub mod tools;
pub mod updates;
pub mod welcome;
pub mod widgets;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::*;
use noraway_core::crosshair::active_crosshair_config;
use noraway_core::state::save_state;
use noraway_core::theme::ThemeStyle;
use noraway_core::types::*;

use crate::runtime::{Command, Runtime, Shared};
use tools::LaunchUi;
use updates::{AdminUi, UpdateUi};

pub use controls::{Field, SliderId};
pub use welcome::clean_name;
use welcome::WelcomePhase;

pub const WINDOW_W: f32 = 1360.0;
pub const WINDOW_H: f32 = 880.0;
pub const MIN_WINDOW_W: f32 = 1140.0;
pub const MIN_WINDOW_H: f32 = 760.0;
/// Design width of a screen: the 1360 window width minus the 22 px side padding.
/// Screens stay this wide and are centred when the window is wider.
pub const CONTENT_MAX_W: f32 = 1316.0;

/// Longest name the welcome screen and the name card accept.
pub const NAME_MAX: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Crosshair,
    Speed,
    Optimizer,
    Mouse,
    Tools,
    Appearance,
}

impl Screen {
    pub const ALL: [Screen; 6] = [
        Screen::Crosshair,
        Screen::Speed,
        Screen::Optimizer,
        Screen::Mouse,
        Screen::Tools,
        Screen::Appearance,
    ];

    pub fn tab(self) -> &'static str {
        match self {
            Screen::Crosshair => "Crosshair",
            Screen::Speed => "Noraway speed",
            Screen::Optimizer => "Optimizer",
            Screen::Mouse => "Mouse",
            Screen::Tools => "Tools",
            Screen::Appearance => "Theme",
        }
    }
}

/// The six colours of the Custom style that can be edited on the Theme screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeColorSlot {
    Bg,
    Card,
    Accent,
    Accent2,
    Text,
    Border,
}

impl ThemeColorSlot {
    pub const ALL: [ThemeColorSlot; 6] = [
        ThemeColorSlot::Bg,
        ThemeColorSlot::Card,
        ThemeColorSlot::Accent,
        ThemeColorSlot::Accent2,
        ThemeColorSlot::Text,
        ThemeColorSlot::Border,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeColorSlot::Bg => "Background",
            ThemeColorSlot::Card => "Card",
            ThemeColorSlot::Accent => "Accent",
            ThemeColorSlot::Accent2 => "Accent 2",
            ThemeColorSlot::Text => "Text",
            ThemeColorSlot::Border => "Border",
        }
    }
}

pub struct NorawayApp {
    pub state: PersistedState,
    /// User pictures for the character looks, loaded from the app data folder.
    pub custom_art: std::collections::HashMap<&'static str, std::sync::Arc<Image>>,
    pub runtime: Runtime,
    pub shared: Shared,
    pub screen: Screen,
    pub input_focus: FocusHandle,
    pub editing: Option<Field>,
    pub edit_text: String,
    /// Name typed on the welcome screen or in the name card (not saved until confirmed).
    pub name_draft: String,
    /// True when a confirm found the name empty: shows the small hint.
    pub name_error: bool,
    welcome_phase: WelcomePhase,
    /// Counts greetings so the Hello animation plays again after a logout.
    welcome_seq: u64,
    pub toast: Option<(u64, String)>,
    toast_until: Option<Instant>,
    toast_seq: u64,
    pub dragging_slider: Option<SliderId>,
    drag_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    dirty: bool,
    save_due: Option<Instant>,
    pub history: noraway_core::history::RateHistory,
    history_tick: u32,
    pub prev_rate: Option<f32>,
    /// Counts tab switches so the page animation plays again.
    anim_seq: u64,
    /// In-app update state and the background check/download channel.
    pub update_ui: UpdateUi,
    /// Windows administrator question state.
    pub admin_ui: AdminUi,
    /// Tools tab Quick launch worker state.
    pub launch_ui: LaunchUi,
    /// Name typed for the next saved profile (not persisted).
    pub profile_draft: String,
    /// Crosshair share code typed or copied on the Crosshair screen (not saved).
    pub share_draft: String,
    /// Auto game profiles: which game's mapped profile is loaded now.
    pub auto_profile: noraway_core::auto_profile::AutoProfileState,
    /// Session log tracker for the optimizer games.
    pub session: noraway_core::session::SessionTracker,
    /// Game key shown in the optimizer detail card (not persisted).
    pub optimizer_game: String,
    /// Answers for running games this session (Yes or No). An answer is kept
    /// only while that game runs, so the next launch asks again (not persisted).
    pub optimizer_ask: noraway_core::optimizer::AskState,
    /// What the last "Turn all on" or "Turn all off" press changed: tone and
    /// text shown under the buttons (not persisted).
    pub optimizer_batch_note: Option<(u32, String)>,
    /// Hand-added game form drafts on the Optimizer screen (not persisted).
    pub manual_name: String,
    pub manual_exe: String,
    pub manual_folder: String,
    /// True after the Optimizer screen asked for one installed-game scan.
    optimizer_scan_asked: bool,
    /// PC readiness rows (read-only check on the Optimizer screen).
    pub readiness: Vec<noraway_core::readiness::ReadinessRow>,
    pub readiness_loaded: bool,
    pub readiness_supported: bool,
    session_tick: u32,
    /// Live system numbers for the Tools tab (read about once a second).
    pub sys_snapshot: noraway_core::tools::SystemSnapshot,
    sys_tick: u32,
    /// Local day key ("YYYY-MM-DD") for today's play time.
    day_key: String,
    /// Seconds in the current play session (0 = no tracked game runs now).
    pub play_session_seconds: f64,
    /// Length of the last finished play session and its game names.
    pub last_session_seconds: f64,
    pub session_games_now: Vec<String>,
    pub last_session_games: Vec<String>,
    /// Play seconds since the last break reminder.
    pub play_since_break: f64,
    tools_save_tick: u32,
    overlay_toggle_seen: u64,
    last_tick: Option<Instant>,
    /// Step of the first-run tour (0-3). Shown until the tour is done or skipped.
    pub tour_step: usize,
    shutdown_done: bool,
    _subscriptions: Vec<Subscription>,
}

impl NorawayApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut state = noraway_core::state::load_state();
        // Every optimizer switch starts off, and nothing is applied on its own.
        // When a game starts Noraway asks first; only Yes turns its switches on.
        let optimizer_was_on = noraway_core::optimizer::switch_all_optimizers_off(&mut state);
        // Noraway opens on the welcome screen every time. Only the name is
        // remembered in the state file; `started` counts for this run only.
        state.started = false;
        state.profile_name = clean_name(&state.profile_name);
        let day_key = crate::platform::local_day();
        state.tools = state.tools.normalize();
        state.tools.playtime.roll(&day_key);
        let sys_snapshot = crate::platform::system_snapshot();
        let name_draft = state.profile_name.clone();
        let runtime = Runtime::start();
        let input_focus = cx.focus_handle();
        let session = noraway_core::session::SessionTracker::from_log(&state.session_log);
        let custom_art = crate::character_art::load_all();
        let mut app = Self {
            state,
            custom_art,
            runtime,
            shared: Shared::default(),
            screen: Screen::Crosshair,
            input_focus,
            editing: None,
            edit_text: String::new(),
            name_draft,
            name_error: false,
            welcome_phase: WelcomePhase::Name,
            welcome_seq: 0,
            toast: None,
            toast_until: None,
            toast_seq: 0,
            dragging_slider: None,
            drag_bounds: Rc::new(Cell::new(None)),
            dirty: optimizer_was_on,
            save_due: if optimizer_was_on { Some(Instant::now()) } else { None },
            history: noraway_core::history::RateHistory::new(240),
            history_tick: 0,
            prev_rate: None,
            anim_seq: 0,
            update_ui: UpdateUi::new(),
            admin_ui: AdminUi::new(),
            launch_ui: LaunchUi::new(),
            profile_draft: String::new(),
            share_draft: String::new(),
            auto_profile: noraway_core::auto_profile::AutoProfileState::new(),
            session,
            optimizer_game: "fortnite".to_string(),
            optimizer_ask: noraway_core::optimizer::AskState::new(),
            optimizer_batch_note: None,
            manual_name: String::new(),
            manual_exe: String::new(),
            manual_folder: String::new(),
            optimizer_scan_asked: false,
            readiness: Vec::new(),
            readiness_loaded: false,
            readiness_supported: false,
            session_tick: 0,
            sys_snapshot,
            sys_tick: 0,
            day_key,
            play_session_seconds: 0.0,
            last_session_seconds: 0.0,
            session_games_now: Vec::new(),
            last_session_games: Vec::new(),
            play_since_break: 0.0,
            tools_save_tick: 0,
            overlay_toggle_seen: 0,
            last_tick: None,
            tour_step: 0,
            shutdown_done: false,
            _subscriptions: Vec::new(),
        };

        // Apply the saved UI colour style before the first frame.
        theme::apply_theme(&app.state.theme);

        // Push the saved settings to the engine and to the optimizer watcher.
        app.push_overlay();
        app.runtime.send(Command::SetOverlayKey(app.state.crosshair.overlay_hotkey.clone()));
        for rec in app.state.optimizer_pending.values() {
            app.runtime.send(Command::RestorePending(rec.clone()));
        }
        app.sync_manual_games();
        app.sync_optimizers();
        if app.state.optimize {
            app.runtime.send(Command::SetSpeed(true));
        }
        app.shared = app.runtime.snapshot();
        app.init_updates(cx);

        // System tray (Windows), Start with Windows value and start minimized.
        #[cfg(windows)]
        {
            if let Some(hwnd) = window_hwnd(window) {
                crate::platform::tray_attach_window(hwnd);
                // Show the Noraway icon in the title bar and on the taskbar.
                crate::platform::win::icon::set_window_icon(hwnd);
            }
            let _ = crate::platform::tray_start();
            // Keep the Run value in step with the saved switch (the exe path may have moved).
            let _ = crate::platform::set_autostart(app.state.tray.start_with_windows);
            if app.state.tray.start_minimized && crate::platform::tray_supported() {
                crate::platform::tray_hide();
            }
        }
        #[cfg(not(windows))]
        {
            if app.state.tray.start_minimized {
                window.minimize_window();
            }
        }

        // Close to tray: the close button (and Alt+F4) hides the window while
        // the app keeps running. Tray menu Exit quits for real.

        // Poll the runtime about 25 times per second.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(40)).await;
                if this.update(cx, |app, cx| app.poll(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        // Save and stop everything when the window closes.
        let sub = cx.on_app_quit(|app, _cx| {
            app.shutdown();
            async {}
        });
        app._subscriptions.push(sub);

        let close_entity = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_window, cx| {
            let Some(entity) = close_entity.upgrade() else {
                return true;
            };
            let app = entity.read(cx);
            if app.shutdown_done {
                return true;
            }
            if app.state.tray.close_to_tray && crate::platform::tray_supported() {
                let _ = save_state(&app.state);
                crate::platform::tray_hide();
                return false;
            }
            true
        });

        app
    }

    // ---------- runtime helpers ----------

    pub fn push_overlay(&self) {
        let cfg = active_crosshair_config(&self.state.crosshair);
        self.runtime.set_overlay(
            self.state.crosshair.enabled,
            &cfg,
            self.state.crosshair.overlay_monitor,
        );
    }

    /// Every game key the optimizer should know: the current list (catalog plus
    /// installed games found on this PC) and games saved in the state file.
    pub fn optimizer_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = if self.shared.games.is_empty() {
            noraway_core::games::CATALOG.iter().map(|g| g.key.to_string()).collect()
        } else {
            self.shared.games.iter().map(|g| g.key.clone()).collect()
        };
        for game in &self.state.manual_games {
            if !keys.contains(&game.key) {
                keys.push(game.key.clone());
            }
        }
        for key in self.state.optimizer_games.keys() {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
        keys
    }

    /// Send the hand-added games to the watcher and the game list.
    pub fn sync_manual_games(&self) {
        self.runtime.send(Command::SetManualGames(self.state.manual_games.clone()));
    }

    /// Send the live optimizer switches to the watcher (after a profile load or auto switch).
    pub fn sync_optimizers(&self) {
        for key in self.optimizer_keys() {
            self.runtime
                .send(Command::SetOptimizer(key.clone(), self.state.optimizer_for(&key)));
        }
    }

    /// Read the PC readiness values again (read-only).
    pub fn refresh_readiness(&mut self, cx: &mut Context<Self>) {
        let input = crate::platform::readiness();
        self.readiness_supported = input.supported;
        self.readiness = noraway_core::readiness::build_readiness(&input);
        self.readiness_loaded = true;
        cx.notify();
    }

    /// Load or restore a game's mapped profile when the running games change.
    pub fn check_auto_profile(&mut self, cx: &mut Context<Self>) {
        let running = self.shared.running_games.clone();
        if let Some(outcome) = self.auto_profile.update(&mut self.state, &running) {
            // An automatic profile switch never turns an optimizer on by itself:
            // the game that just started still needs a Yes on the ask first.
            if matches!(outcome, noraway_core::auto_profile::AutoProfileOutcome::Loaded { .. }) {
                noraway_core::optimizer::switch_all_optimizers_off(&mut self.state);
            }
            self.after_change(cx);
            self.sync_optimizers();
            self.toast(cx, noraway_core::auto_profile::outcome_text(&outcome));
        }
    }

    /// Clear the session log and keep counting from zero.
    pub fn reset_session_log(&mut self, cx: &mut Context<Self>) {
        self.session.reset();
        self.session_tick = 0;
        let log = self.session.log();
        self.edit(cx, move |s| s.session_log = log);
        self.toast(cx, "Session log cleared.");
    }

    /// Apply a state change, tell the engine, update the overlay and schedule a save.
    pub fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut PersistedState)) {
        f(&mut self.state);
        self.after_change(cx);
    }

    /// Image for a character look: the user's own picture when set,
    /// otherwise the built-in art from the exe assets.
    pub fn art_source(&self, style: ThemeStyle) -> ImageSource {
        if let Some(image) = self.custom_art.get(style.id()) {
            return image.clone().into();
        }
        SharedString::from(format!("characters/{}", style.character_art().unwrap_or(""))).into()
    }

    pub fn after_change(&mut self, cx: &mut Context<Self>) {
        theme::apply_theme(&self.state.theme);
        self.push_overlay();
        self.runtime.send(Command::SetOverlayKey(self.state.crosshair.overlay_hotkey.clone()));
        self.dirty = true;
        self.save_due = Some(Instant::now());
        cx.notify();
    }

    pub fn save_now(&mut self) {
        let log = self.session.log();
        if self.state.session_log != log {
            self.state.session_log = log;
        }
        let _ = save_state(&self.state);
        self.dirty = false;
        self.save_due = None;
    }

    pub fn shutdown(&mut self) {
        if self.shutdown_done {
            return;
        }
        self.shutdown_done = true;
        self.save_now();
        self.runtime.send(Command::Shutdown);
        // Give the engine a moment to put priorities back before the process exits.
        std::thread::sleep(Duration::from_millis(120));
        crate::platform::tray_stop();
    }

    pub fn toast(&mut self, cx: &mut Context<Self>, text: impl Into<String>) {
        self.toast_seq += 1;
        self.toast = Some((self.toast_seq, text.into()));
        self.toast_until = Some(Instant::now() + Duration::from_millis(3400));
        cx.notify();
    }

    // ---------- poll loop ----------

    fn poll(&mut self, cx: &mut Context<Self>) {
        // "Exit Noraway" in the tray menu quits the app through the normal shutdown.
        if crate::platform::tray_take_exit() {
            self.shutdown();
            cx.quit();
            return;
        }
        self.poll_updates(cx);
        self.poll_admin(cx);
        self.poll_launch(cx);
        self.poll_welcome(cx);
        if self.refresh_admin() {
            cx.notify();
        }
        let snap = self.runtime.snapshot();
        let old = &self.shared;
        let changed = snap.monitor.source != old.monitor.source
            || snap.monitor.mouse != old.monitor.mouse
            || snap.monitor.keyboard != old.monitor.keyboard
            || snap.monitor.devices != old.monitor.devices
            || snap.monitor.helper_connected != old.monitor.helper_connected
            || snap.monitor.helper_error != old.monitor.helper_error
            || snap.monitor.helper_version != old.monitor.helper_version
            || snap.monitor.mouse_polling_hz != old.monitor.mouse_polling_hz
            || snap.monitor.mouse_polling_samples != old.monitor.mouse_polling_samples
            || snap.speed != old.speed
            || snap.optimizer != old.optimizer
            || snap.games != old.games
            || snap.gamepads != old.gamepads
            || snap.running_games != old.running_games
            || snap.click_test != old.click_test
            || snap.overlay_toggle_seq != old.overlay_toggle_seq;
        let games_changed = snap.games != old.games;
        let overlay_toggle_seq = snap.overlay_toggle_seq;
        let pending_changed = snap.pending != old.pending;
        let pending = snap.pending.clone();
        self.shared = snap;
        if games_changed {
            // The installed-game list changed: hand the saved switches for the
            // new games to the watcher (every new game starts with all switches off).
            self.sync_optimizers();
        }
        if changed {
            cx.notify();
        }

        // Overlay show/hide key pressed in any window: flip the same switch as the UI toggle.
        if overlay_toggle_seq > self.overlay_toggle_seen {
            self.overlay_toggle_seen = overlay_toggle_seq;
            if crate::platform::overlay_supported() {
                let on = !self.state.crosshair.enabled;
                self.edit(cx, |s| s.crosshair.enabled = on);
                self.toast(cx, if on { "Crosshair overlay is on." } else { "Crosshair overlay is off." });
            }
        }

        // Live rate history: 240 samples, one every 240 ms, so the graph shows 60 seconds.
        if matches!(self.screen, Screen::Speed | Screen::Mouse) && self.state.started {
            self.history_tick += 1;
            if self.history_tick >= 6 {
                self.history_tick = 0;
                let rate = self.shared.monitor.mouse.rate + self.shared.monitor.keyboard.rate;
                self.history.push(rate);
                cx.notify();
            }
        } else if self.history_tick != 0 {
            self.history_tick = 0;
        }

        // Remember pending restore records in the state file so a crash can be undone.
        if pending_changed || pending != self.pending_in_state() {
            let mut diff = false;
            let cur = self.pending_in_state();
            let mut keys: Vec<String> = cur.keys().cloned().collect();
            for key in pending.keys() {
                if !keys.contains(key) {
                    keys.push(key.clone());
                }
            }
            for key in keys {
                let now = pending.get(&key).cloned();
                let before = cur.get(&key).cloned();
                if now != before {
                    self.state.set_pending_restore_for(&key, now);
                    diff = true;
                }
            }
            if diff {
                self.dirty = true;
                self.save_due = Some(Instant::now());
            }
        }

        // Auto game profiles and the session log.
        self.check_auto_profile(cx);
        // Ask before optimizing: forget answers for closed games and note the
        // games whose switch is already on.
        self.poll_optimizer_ask(cx);
        let now = Instant::now();
        let dt_ms = self
            .last_tick
            .map(|t| now.duration_since(t).as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        self.last_tick = Some(now);
        let live_rate = self.shared.monitor.mouse.rate + self.shared.monitor.keyboard.rate;
        let session_changed = self.session.tick(
            dt_ms,
            &self.shared.running_games,
            &self.shared.optimizer,
            live_rate,
        );
        if session_changed {
            self.session_tick += 1;
            // About every 5 seconds (the poll runs 25 times per second).
            if self.session_tick >= 125 {
                self.session_tick = 0;
                let log = self.session.log();
                if self.state.session_log != log {
                    self.state.session_log = log;
                    self.dirty = true;
                    self.save_due = Some(Instant::now());
                }
            }
        }

        // Tools tab: play-time counters, the live session timer and break reminders.
        // Only tracked game time counts (Windows game detection feeds `running_games`).
        let dt_secs = if dt_ms.is_finite() && dt_ms > 0.0 { dt_ms.min(1000.0) / 1000.0 } else { 0.0 };
        let running = self.shared.running_games.clone();
        if !running.is_empty() && self.state.started {
            let day = self.day_key.clone();
            self.state.tools.playtime.add(&day, dt_secs);
            self.play_session_seconds += dt_secs;
            self.play_since_break += dt_secs;
            self.session_games_now = running.iter().map(|k| self.game_name(k)).collect();
            self.tools_save_tick = self.tools_save_tick.wrapping_add(1);
            if self.tools_save_tick >= 125 {
                // Save the play-time numbers about every 5 seconds.
                self.tools_save_tick = 0;
                self.dirty = true;
                self.save_due = Some(Instant::now());
            }
            let minutes = self.state.tools.playtime.break_minutes;
            if minutes > 0 && self.play_since_break >= minutes as f64 * 60.0 {
                self.play_since_break = 0.0;
                self.toast(cx, format!("You have played for {minutes} minutes. Take a short break and stretch."));
            }
        } else if self.play_session_seconds > 0.0 {
            self.last_session_seconds = self.play_session_seconds;
            self.last_session_games = self.session_games_now.clone();
            self.play_session_seconds = 0.0;
            self.session_games_now.clear();
            self.tools_save_tick = 0;
            self.dirty = true;
            self.save_due = Some(Instant::now());
            if matches!(self.screen, Screen::Tools) {
                cx.notify();
            }
        }

        // About once a second: read the system numbers and roll the play-time day.
        self.sys_tick = self.sys_tick.wrapping_add(1);
        if self.sys_tick >= 25 {
            self.sys_tick = 0;
            let snap = crate::platform::system_snapshot();
            let tools_open = matches!(self.screen, Screen::Tools) && self.state.started;
            if snap != self.sys_snapshot {
                self.sys_snapshot = snap;
                if tools_open {
                    cx.notify();
                }
            }
            self.refresh_day_key();
            if tools_open {
                cx.notify();
            }
        }

        // Toast lifetime.
        if let Some(until) = self.toast_until {
            if Instant::now() >= until {
                self.toast = None;
                self.toast_until = None;
                cx.notify();
            }
        }

        // Debounced save (about 150 ms after the last change).
        if self.dirty {
            if let Some(due) = self.save_due {
                if Instant::now().duration_since(due) >= Duration::from_millis(150) {
                    self.save_now();
                }
            }
        }
    }

    /// Move today's play time to a new day when the local date changes.
    fn refresh_day_key(&mut self) {
        let today = crate::platform::local_day();
        if today.is_empty() || today == self.day_key {
            return;
        }
        self.day_key = today.clone();
        if self.state.tools.playtime.roll(&today) {
            self.dirty = true;
            self.save_due = Some(Instant::now());
        }
    }

    fn pending_in_state(&self) -> std::collections::BTreeMap<String, OptimizerPendingRestore> {
        self.state
            .optimizer_pending
            .iter()
            .filter(|(_, r)| r.pid > 0)
            .map(|(k, r)| (k.clone(), r.clone()))
            .collect()
    }
}

/// Raw window handle of the main window, for the Windows tray icon.
#[cfg(windows)]
fn window_hwnd(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    // Call the trait method: gpui::Window has its own `window_handle` method.
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldStyle {
    Title,
    Input,
    Hex,
}

/// Format a float without a trailing ".0".
pub fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.001 {
        format!("{:.0}", v.round())
    } else {
        format!("{v:.1}")
    }
}
