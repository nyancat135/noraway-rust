//! The main GPUI view: window layout, header, start screen, input handling,
//! the poll loop and shared helpers for every screen.

pub mod appearance;
pub mod bindings;
pub mod controller;
pub mod crosshair_screen;
pub mod extras;
pub mod fortnite;
pub mod mouse;
pub mod optimizer_screen;
pub mod pads;
pub mod sequence_editor;
pub mod speed;
pub mod theme;
pub mod updates;
pub mod widgets;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::*;
use noraway_core::crosshair::active_crosshair_config;
use noraway_core::format::describe_trigger;
use noraway_core::host::HostConfig;
use noraway_core::optimizer::normalize_plan_guid;
use noraway_core::state::save_state;
use noraway_core::types::*;

use crate::runtime::{Command, Runtime, Shared};
use theme::*;
use updates::{AdminUi, UpdateUi};
use widgets::*;

pub const WINDOW_W: f32 = 1360.0;
pub const WINDOW_H: f32 = 880.0;
pub const MIN_WINDOW_W: f32 = 1140.0;
pub const MIN_WINDOW_H: f32 = 760.0;
/// Design width of a screen: the 1360 window width minus the 22 px side padding.
/// Screens stay this wide and are centred when the window is wider.
pub const CONTENT_MAX_W: f32 = 1316.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Bindings,
    Fortnite,
    Controller,
    Speed,
    Optimizer,
    Mouse,
    Crosshair,
    Appearance,
}

impl Screen {
    pub const ALL: [Screen; 8] = [
        Screen::Bindings,
        Screen::Fortnite,
        Screen::Controller,
        Screen::Speed,
        Screen::Optimizer,
        Screen::Mouse,
        Screen::Crosshair,
        Screen::Appearance,
    ];

    pub fn tab(self) -> &'static str {
        match self {
            Screen::Bindings => "Bindings",
            Screen::Fortnite => "Fortnite",
            Screen::Controller => "Input settings",
            Screen::Speed => "Noraway speed",
            Screen::Optimizer => "Optimizer",
            Screen::Mouse => "Mouse",
            Screen::Crosshair => "Crosshair",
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

/// Text fields that can be edited in place.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    PlayerName,
    MouseName,
    PresetName,
    BindingName,
    Slot(GameSlotId),
    Hex,
    ThemeColor(ThemeColorSlot),
    /// Name field for "Save current as profile" on the Theme tab.
    ProfileDraft,
    /// Crosshair share code field on the Crosshair screen.
    ShareCode,
}

/// Sliders that can be dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderId {
    Hold,
    Repeat,
    RunCount,
    DotSize,
    ArmTop,
    ArmBottom,
    ArmLeft,
    ArmRight,
    Thickness,
    Gap,
    OutlineThickness,
    Opacity,
    Rotation,
    Scale,
    PadGap,
    Delay(u64),
}

/// Inline pickers (no popup windows: the choices open in a tray under the control).
#[derive(Clone, Debug, PartialEq)]
pub enum Picker {
    TriggerKey,
    TriggerMouse,
    ActionKey(String),
    ActionPadButton(String),
    ActionPadKey(String),
    ActionMouse(String),
    PadKey,
}

pub struct NorawayApp {
    pub state: PersistedState,
    pub runtime: Runtime,
    pub shared: Shared,
    pub screen: Screen,
    pub input_focus: FocusHandle,
    pub editing: Option<Field>,
    pub edit_text: String,
    pub toast: Option<(u64, String)>,
    toast_until: Option<Instant>,
    toast_seq: u64,
    pub seq_open: bool,
    /// When set, the sequence editor edits this sequence instead of the selected preset's one.
    pub edit_sequence_id: Option<String>,
    pub open_picker: Option<Picker>,
    pub open_chip: Option<String>,
    pub capturing: bool,
    capture_seq_seen: u64,
    pad_seq_seen: u64,
    pub pad_capture: bool,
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
    /// Name typed for the next saved profile (not persisted).
    pub profile_draft: String,
    /// Crosshair share code typed or copied on the Crosshair screen (not persisted).
    pub share_draft: String,
    /// Step of the first-run tour (0-3). Shown until the tour is done or skipped.
    pub tour_step: usize,
    record_seq_seen: u64,
    shutdown_done: bool,
    _subscriptions: Vec<Subscription>,
}

impl NorawayApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = noraway_core::state::load_state();
        let runtime = Runtime::start();
        let input_focus = cx.focus_handle();
        let mut app = Self {
            state,
            runtime,
            shared: Shared::default(),
            screen: Screen::Bindings,
            input_focus,
            editing: None,
            edit_text: String::new(),
            toast: None,
            toast_until: None,
            toast_seq: 0,
            seq_open: false,
            edit_sequence_id: None,
            open_picker: None,
            open_chip: None,
            capturing: false,
            capture_seq_seen: 0,
            pad_seq_seen: 0,
            pad_capture: false,
            dragging_slider: None,
            drag_bounds: Rc::new(Cell::new(None)),
            dirty: false,
            save_due: None,
            history: noraway_core::history::RateHistory::new(240),
            history_tick: 0,
            prev_rate: None,
            anim_seq: 0,
            update_ui: UpdateUi::new(),
            admin_ui: AdminUi::new(),
            profile_draft: String::new(),
            share_draft: String::new(),
            tour_step: 0,
            record_seq_seen: 0,
            shutdown_done: false,
            _subscriptions: Vec::new(),
        };

        // Apply the saved UI colour style before the first frame.
        theme::apply_theme(&app.state.theme);

        // Push the saved settings to the engine and to the optimizer watcher.
        app.push_sync();
        app.push_overlay();
        app.runtime.send(Command::SetToggleKey(app.state.toggle_hotkey.clone()));
        for game in OptimizerGameId::ALL {
            if let Some(rec) = app.state.pending_restore_for(game) {
                app.runtime.send(Command::RestorePending(rec));
            }
            let settings = app.state.optimizer_for(game);
            app.runtime.send(Command::SetOptimizer(game, settings));
        }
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
        // the app and its macros keep running. Tray menu Exit quits for real.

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

    pub fn host_config(&self) -> HostConfig {
        HostConfig {
            macros_enabled: self.state.macros_enabled,
            presets: self.state.presets.clone(),
            sequences: self.state.sequences.clone(),
            controller_bindings: self.state.controller_bindings.clone(),
        }
    }

    pub fn push_sync(&self) {
        self.runtime.send(Command::Sync(self.host_config()));
    }

    pub fn push_overlay(&self) {
        let cfg = active_crosshair_config(&self.state.crosshair);
        self.runtime.set_overlay(self.state.crosshair.enabled, &cfg);
    }

    /// Apply a state change, tell the engine, update the overlay and schedule a save.
    pub fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut PersistedState)) {
        f(&mut self.state);
        self.after_change(cx);
    }

    pub fn after_change(&mut self, cx: &mut Context<Self>) {
        theme::apply_theme(&self.state.theme);
        self.push_sync();
        self.push_overlay();
        self.runtime.send(Command::SetToggleKey(self.state.toggle_hotkey.clone()));
        self.dirty = true;
        self.save_due = Some(Instant::now());
        cx.notify();
    }

    pub fn save_now(&mut self) {
        let _ = save_state(&self.state);
        self.dirty = false;
        self.save_due = None;
    }

    pub fn shutdown(&mut self) {
        if self.shutdown_done {
            return;
        }
        self.shutdown_done = true;
        if self.capturing || self.pad_capture {
            self.runtime.send(Command::SetCapture(false));
        }
        if let Ok(mut s) = self.runtime.shared.lock() {
            s.pad_capture = false;
        }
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

    pub fn host_running(&self, key: &str) -> bool {
        self.shared.host.running.iter().any(|r| r.key == key)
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
        if self.refresh_admin() {
            cx.notify();
        }
        let snap = self.runtime.snapshot();
        let old = &self.shared;
        let changed = snap.host != old.host
            || snap.monitor.source != old.monitor.source
            || snap.monitor.mouse != old.monitor.mouse
            || snap.monitor.keyboard != old.monitor.keyboard
            || snap.monitor.devices != old.monitor.devices
            || snap.monitor.helper_connected != old.monitor.helper_connected
            || snap.monitor.helper_error != old.monitor.helper_error
            || snap.monitor.helper_version != old.monitor.helper_version
            || snap.speed != old.speed
            || snap.optimizer != old.optimizer
            || snap.gamepads != old.gamepads;
        let capture_seq = snap.capture_hit.as_ref().map(|c| c.0);
        let old_capture_seq = self.shared.capture_hit.as_ref().map(|c| c.0);
        let pad_seq = snap.pad_capture_hit.as_ref().map(|c| c.0);
        let old_pad_seq = self.shared.pad_capture_hit.as_ref().map(|c| c.0);
        let pending_changed = snap.pending != old.pending;
        let capture = snap.capture_hit.clone();
        let pad_hit = snap.pad_capture_hit.clone();
        let record_hit = snap.record_hit.clone();
        let pending = snap.pending.clone();
        self.shared = snap;
        if changed || capture_seq != old_capture_seq || pad_seq != old_pad_seq {
            cx.notify();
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

        // Macro recorder finished: turn the recorded steps into a new editable sequence.
        if let Some((seq, steps)) = record_hit {
            if seq > self.record_seq_seen {
                self.record_seq_seen = seq;
                self.finish_recorded_macro(cx, steps);
            }
        }

        // Trigger captured on the Bindings screen.
        if let Some((seq, trigger)) = capture {
            if seq > self.capture_seq_seen {
                self.capture_seq_seen = seq;
                self.capturing = false;
                let selected = self.state.ui.selected_preset_id.clone();
                match trigger {
                    Some(t) => {
                        let text = describe_trigger(&t);
                        self.edit(cx, |s| {
                            if let Some(p) = s.presets.iter_mut().find(|p| p.id == selected) {
                                p.trigger = t;
                            }
                        });
                        // Write the new trigger to disk at once so it survives a close or crash.
                        self.save_now();
                        self.toast(cx, format!("{text} is now the trigger. Saved."));
                    }
                    None => {
                        self.toast(cx, "Trigger capture cancelled.");
                    }
                }
                cx.notify();
            }
        }

        // Controller button chosen with "Set trigger".
        if let Some((seq, button, _)) = pad_hit {
            if seq > self.pad_seq_seen {
                self.pad_seq_seen = seq;
                if self.pad_capture {
                    self.pad_capture = false;
                    if let Ok(mut s) = self.runtime.shared.lock() {
                        s.pad_capture = false;
                    }
                    let before = self.state.ui.controller_button;
                    self.edit(cx, |s| s.ui.controller_button = button);
                    if before != button {
                        self.toast(cx, format!("{} selected.", pads::btn_label(self.state.ui.controller_tab, button)));
                    }
                    cx.notify();
                }
            }
        }

        // Remember pending restore records in the state file so a crash can be undone.
        if pending_changed || pending != self.pending_in_state() {
            let mut diff = false;
            let cur = self.pending_in_state();
            for game in OptimizerGameId::ALL {
                let i = game.index();
                if pending[i] != cur[i] {
                    self.state.set_pending_restore_for(game, pending[i].clone());
                    diff = true;
                }
            }
            if diff {
                self.dirty = true;
                self.save_due = Some(Instant::now());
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

    fn pending_in_state(&self) -> [Option<OptimizerPendingRestore>; 5] {
        std::array::from_fn(|i| self.state.pending_restore_for(OptimizerGameId::ALL[i]))
    }

    // ---------- trigger capture ----------

    pub fn start_trigger_capture(&mut self, cx: &mut Context<Self>) {
        if self.capturing {
            return;
        }
        self.capturing = true;
        self.open_picker = None;
        self.runtime.send(Command::SetCapture(true));
        cx.notify();
    }

    pub fn cancel_capture(&mut self, cx: &mut Context<Self>) {
        if self.capturing {
            self.capturing = false;
            self.runtime.send(Command::SetCapture(false));
            cx.notify();
        }
        if self.pad_capture {
            self.pad_capture = false;
            if let Ok(mut s) = self.runtime.shared.lock() {
                s.pad_capture = false;
            }
            cx.notify();
        }
    }

    // ---------- text fields ----------

    fn field_text(&self, field: &Field) -> Option<String> {
        match field {
            Field::PlayerName => Some(self.state.profile_name.clone()),
            Field::MouseName => Some(self.state.mouse.device_name.clone()),
            Field::PresetName => self.selected_preset().map(|p| p.name.clone()),
            Field::BindingName => {
                let button = self.state.ui.controller_button;
                Some(match self.state.controller_bindings.iter().find(|b| b.button == button) {
                    Some(b) => b.name.clone(),
                    None => format!("{} macro", pads::btn_label(self.state.ui.controller_tab, button)),
                })
            }
            Field::Slot(slot) => {
                let layout = self.state.ui.bind_tab.layout()?;
                self.selected_preset().map(|p| p.game_buttons.for_layout(layout).get(*slot).to_string())
            }
            Field::Hex => Some(self.effective_crosshair().color),
            Field::ThemeColor(slot) => Some(slot.get(&self.state.theme.custom)),
            Field::ProfileDraft => Some(self.profile_draft.clone()),
            Field::ShareCode => Some(self.share_draft.clone()),
        }
    }

    pub fn begin_edit(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.field_text(&field) else {
            return;
        };
        self.edit_text = match field {
            Field::Hex | Field::ThemeColor(_) => text.trim_start_matches('#').to_uppercase(),
            _ => text,
        };
        self.editing = Some(field);
        window.focus(&self.input_focus, cx);
        cx.notify();
    }

    fn on_edit_key(&mut self, field: Field, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.editing.as_ref() != Some(&field) {
            return;
        }
        let key = ev.keystroke.key.as_str();
        match key {
            "escape" | "enter" | "tab" => {
                self.editing = None;
                self.edit_text.clear();
                cx.notify();
                return;
            }
            "backspace" => {
                self.edit_text.pop();
            }
            _ => {
                if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.platform && !ev.keystroke.modifiers.alt {
                    if key == "space" {
                        self.edit_text.push(' ');
                    } else if let Some(ch) = ev.keystroke.key_char.as_ref() {
                        if !ch.chars().any(|c| c.is_control()) {
                            self.edit_text.push_str(ch);
                        }
                    }
                }
            }
        }
        match field {
            Field::Hex | Field::ThemeColor(_) => {
                self.edit_text.retain(|c| c.is_ascii_hexdigit());
                self.edit_text.truncate(6);
                let text = self.edit_text.clone();
                if text.len() == 6 {
                    self.commit_field(&field, &text, cx);
                } else {
                    cx.notify();
                }
            }
            _ => {
                // Share codes are case-sensitive base64url text: keep only code characters.
                if field == Field::ShareCode {
                    self.edit_text.retain(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/' | '='));
                }
                let limit = match field {
                    Field::PlayerName => 24,
                    Field::MouseName => 40,
                    Field::PresetName | Field::BindingName | Field::ProfileDraft => 32,
                    Field::ShareCode => 600,
                    _ => 24,
                };
                let text: String = self.edit_text.chars().take(limit).collect();
                self.edit_text = text.clone();
                self.commit_field(&field, &text, cx);
            }
        }
    }

    fn commit_field(&mut self, field: &Field, text: &str, cx: &mut Context<Self>) {
        match field {
            Field::PlayerName => {
                self.edit(cx, |s| s.profile_name = text.to_string());
            }
            Field::MouseName => {
                self.edit(cx, |s| s.mouse.device_name = text.to_string());
            }
            Field::PresetName => {
                let id = self.state.ui.selected_preset_id.clone();
                self.edit(cx, |s| {
                    if let Some(p) = s.presets.iter_mut().find(|p| p.id == id) {
                        p.name = text.to_string();
                    }
                });
            }
            Field::BindingName => {
                let button = self.state.ui.controller_button;
                self.edit(cx, |s| {
                    if let Some(b) = s.controller_bindings.iter_mut().find(|b| b.button == button) {
                        b.name = text.to_string();
                    }
                });
            }
            Field::Slot(slot) => {
                let Some(layout) = self.state.ui.bind_tab.layout() else {
                    return;
                };
                let slot = *slot;
                let id = self.state.ui.selected_preset_id.clone();
                self.edit(cx, |s| {
                    if let Some(p) = s.presets.iter_mut().find(|p| p.id == id) {
                        p.game_buttons.for_layout_mut(layout).set(slot, text.to_string());
                    }
                });
            }
            Field::Hex => {
                let hex = format!("#{}", text.to_ascii_lowercase());
                if !noraway_core::crosshair::is_hex_color(&hex) {
                    return;
                }
                self.edit_custom(cx, |cfg| cfg.color = hex);
            }
            Field::ThemeColor(slot) => {
                let Some(hex) = noraway_core::theme::normalize_hex(text) else {
                    return;
                };
                let slot = *slot;
                self.edit(cx, |s| {
                    slot.set(&mut s.theme.custom, hex);
                    // Editing a custom colour switches the UI to Custom so the change shows at once.
                    s.theme.style = noraway_core::theme::ThemeStyle::Custom;
                });
            }
            Field::ProfileDraft => {
                self.profile_draft = text.to_string();
                cx.notify();
            }
            Field::ShareCode => {
                self.share_draft = text.to_string();
                cx.notify();
            }
        }
    }

    // ---------- sliders ----------

    pub fn drag_to(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(id) = self.dragging_slider else {
            return;
        };
        let Some(bounds) = self.drag_bounds.get() else {
            return;
        };
        let width = bounds.size.width.as_f32().max(1.0);
        let t = ((x.as_f32() - bounds.origin.x.as_f32()) / width).clamp(0.0, 1.0);
        self.set_slider_from_fraction(id, t, cx);
    }

    pub fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.dragging_slider.take().is_some() {
            cx.notify();
        }
    }

    pub fn slider_fraction(&self, id: SliderId) -> f32 {
        let (value, min, max) = self.slider_range(id);
        if max <= min {
            0.0
        } else {
            ((value - min) / (max - min)).clamp(0.0, 1.0)
        }
    }

    pub fn slider_range(&self, id: SliderId) -> (f32, f32, f32) {
        let cfg = self.effective_crosshair();
        match id {
            SliderId::Hold => {
                let v = self.selected_preset().map(|p| p.button_hold_ms).unwrap_or(5) as f32;
                (v, 0.0, 200.0)
            }
            SliderId::Repeat => {
                let v = self.selected_preset().map(|p| p.repeat_gap_ms).unwrap_or(5) as f32;
                (v, 0.0, 500.0)
            }
            SliderId::RunCount => {
                let v = self.selected_preset().map(|p| p.repeat_count.max(1)).unwrap_or(1) as f32;
                (v, 1.0, 50.0)
            }
            SliderId::DotSize => (cfg.dot_size, 1.0, 20.0),
            SliderId::ArmTop => (cfg.arm_top, 0.0, 60.0),
            SliderId::ArmBottom => (cfg.arm_bottom, 0.0, 60.0),
            SliderId::ArmLeft => (cfg.arm_left, 0.0, 60.0),
            SliderId::ArmRight => (cfg.arm_right, 0.0, 60.0),
            SliderId::Thickness => (cfg.thickness, 1.0, 12.0),
            SliderId::Gap => (cfg.gap, 0.0, 40.0),
            SliderId::OutlineThickness => (cfg.outline_thickness, 0.5, 6.0),
            SliderId::Opacity => (cfg.opacity * 100.0, 10.0, 100.0),
            SliderId::Rotation => (cfg.rotation, 0.0, 360.0),
            SliderId::Scale => (cfg.scale, 0.5, 3.0),
            SliderId::PadGap => {
                let v = self
                    .state
                    .controller_bindings
                    .iter()
                    .find(|b| b.button == self.state.ui.controller_button)
                    .map(|b| b.repeat_gap_ms)
                    .unwrap_or(250) as f32;
                (v, 0.0, 5000.0)
            }
            SliderId::Delay(hash) => {
                let v = self
                    .action_id_by_hash(hash)
                    .and_then(|id| self.find_action(&id).cloned())
                    .map(|a| if let MacroAction::Delay { ms, .. } = a { ms as f32 } else { 0.0 })
                    .unwrap_or(50.0);
                (v, 5.0, 1000.0)
            }
        }
    }

    pub fn slider_label(&self, id: SliderId) -> String {
        let (value, _, _) = self.slider_range(id);
        match id {
            SliderId::Hold | SliderId::Repeat | SliderId::PadGap | SliderId::Delay(..) => format!("{} ms", value.round() as i64),
            SliderId::RunCount => {
                let n = value.round() as i64;
                if n <= 1 {
                    "Once".to_string()
                } else {
                    format!("{n} times")
                }
            }
            SliderId::Opacity => format!("{}%", value.round() as i64),
            SliderId::Rotation => format!("{}°", value.round() as i64),
            SliderId::Scale => format!("{:.2}×", value),
            _ => format!("{} px", fmt_num(value)),
        }
    }

    fn set_slider_from_fraction(&mut self, id: SliderId, t: f32, cx: &mut Context<Self>) {
        let (_, min, max) = self.slider_range(id);
        self.set_slider(id, min + (max - min) * t, cx);
    }

    fn set_slider(&mut self, id: SliderId, raw: f32, cx: &mut Context<Self>) {
        match id {
            SliderId::Hold => {
                let v = raw.round().clamp(0.0, 200.0) as u32;
                let pid = self.state.ui.selected_preset_id.clone();
                self.edit(cx, |s| {
                    if let Some(p) = s.presets.iter_mut().find(|p| p.id == pid) {
                        p.button_hold_ms = v;
                    }
                });
            }
            SliderId::Repeat => {
                let v = (raw / 5.0).round().clamp(0.0, 100.0) as u32 * 5;
                let pid = self.state.ui.selected_preset_id.clone();
                self.edit(cx, |s| {
                    if let Some(p) = s.presets.iter_mut().find(|p| p.id == pid) {
                        p.repeat_gap_ms = v;
                    }
                });
            }
            SliderId::RunCount => {
                let v = raw.round().clamp(1.0, 50.0) as u32;
                let pid = self.state.ui.selected_preset_id.clone();
                self.edit(cx, |s| {
                    if let Some(p) = s.presets.iter_mut().find(|p| p.id == pid) {
                        p.repeat_count = v;
                    }
                });
            }
            SliderId::PadGap => {
                let v = (raw / 50.0).round().clamp(0.0, 100.0) as u32 * 50;
                self.ensure_binding(cx);
                let button = self.state.ui.controller_button;
                self.edit(cx, |s| {
                    if let Some(b) = s.controller_bindings.iter_mut().find(|b| b.button == button) {
                        b.repeat_gap_ms = v;
                    }
                });
            }
            SliderId::Delay(hash) => {
                let v = raw.round().clamp(5.0, 1000.0) as u32;
                if let Some(action_id) = self.action_id_by_hash(hash) {
                    self.edit_sequence_action(&action_id, cx, |a| {
                        if let MacroAction::Delay { ms, .. } = a {
                            *ms = v;
                        }
                    });
                }
            }
            _ => {
                let v = match id {
                    SliderId::DotSize => (raw * 2.0).round() / 2.0,
                    SliderId::Thickness | SliderId::Gap | SliderId::OutlineThickness => (raw * 2.0).round() / 2.0,
                    SliderId::Opacity => raw.round() / 100.0,
                    SliderId::Rotation | SliderId::ArmTop | SliderId::ArmBottom | SliderId::ArmLeft | SliderId::ArmRight => raw.round(),
                    SliderId::Scale => (raw * 20.0).round() / 20.0,
                    _ => raw,
                };
                self.edit_custom(cx, |cfg| match id {
                    SliderId::DotSize => cfg.dot_size = v,
                    SliderId::ArmTop => cfg.arm_top = v,
                    SliderId::ArmBottom => cfg.arm_bottom = v,
                    SliderId::ArmLeft => cfg.arm_left = v,
                    SliderId::ArmRight => cfg.arm_right = v,
                    SliderId::Thickness => cfg.thickness = v,
                    SliderId::Gap => cfg.gap = v,
                    SliderId::OutlineThickness => cfg.outline_thickness = v,
                    SliderId::Opacity => cfg.opacity = v,
                    SliderId::Rotation => cfg.rotation = v,
                    SliderId::Scale => cfg.scale = v,
                    SliderId::PadGap => {}
                    _ => {}
                });
            }
        }
    }

    /// One slider row: label, value and a draggable track.
    pub fn slider(&mut self, cx: &mut Context<Self>, id: SliderId, title: &'static str) -> Div {
        let fraction = self.slider_fraction(id);
        let value_text = self.slider_label(id);
        let dragging = self.dragging_slider == Some(id);
        let cell = Rc::new(Cell::new(None));
        let cell_prepaint = cell.clone();
        let cell_down = cell.clone();
        let track = div()
            .relative()
            .h(px(18.0))
            .w_full()
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .top(px(6.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .h(px(6.0))
                    .rounded(px(999.0))
                    .bg(c(0x26272d)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(6.0))
                    .left(px(0.0))
                    .w(relative(fraction))
                    .h(px(6.0))
                    .rounded(px(999.0))
                    .bg(c(ACCENT)),
            )
            .when(fraction > 0.0, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(1.0))
                        .left(relative(fraction))
                        .ml(px(-8.0))
                        .size(px(16.0))
                        .rounded(px(999.0))
                        .border_1()
                        .border_color(c(BG))
                        .bg(if dragging { c(0xffffff) } else { c(ACCENT) }),
                )
            })
            .child(canvas(
                move |bounds, _window, _cx| {
                    cell_prepaint.set(Some(bounds));
                },
                |_bounds, _state, _window, _cx| {},
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this: &mut NorawayApp, ev: &MouseDownEvent, _window, cx| {
                    this.dragging_slider = Some(id);
                    this.drag_bounds = cell_down.clone();
                    this.drag_to(ev.position.x, cx);
                }),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(label(title.to_uppercase()))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value_text),
                    ),
            )
            .child(track)
    }

    /// A text field that can be edited in place. Click it, type, press Enter or Escape to finish.
    pub fn field(
        &mut self,
        cx: &mut Context<Self>,
        field: Field,
        style: FieldStyle,
        placeholder: &'static str,
    ) -> Stateful<Div> {
        let editing = self.editing.as_ref() == Some(&field);
        let text = if editing {
            match &field {
                Field::Hex => format!("#{}", self.edit_text),
                _ => self.edit_text.clone(),
            }
        } else {
            self.field_text(&field).unwrap_or_default()
        };
        let id = SharedString::from(format!("field-{field:?}-{style:?}"));
        let f1 = field.clone();
        let f2 = field.clone();
        let focus = self.input_focus.clone();
        let empty = text.is_empty();
        let mut base = div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .track_focus(&focus)
            .cursor_pointer()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this: &mut NorawayApp, _ev: &MouseDownEvent, window, cx| {
                    this.begin_edit(f1.clone(), window, cx);
                }),
            )
            .on_key_down(
                cx.listener(move |this: &mut NorawayApp, ev: &KeyDownEvent, _window, cx| {
                    this.on_edit_key(f2.clone(), ev, cx);
                }),
            );

        let text_color = if empty { c(DIM) } else { c(TEXT) };
        let show = if empty { placeholder.to_string() } else { text };

        base = match style {
            FieldStyle::Title => base
                .flex_1()
                .px(px(8.0))
                .py(px(2.0))
                .ml(px(-8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(if editing { c(ACCENT) } else { clear() })
                .text_size(px(25.0))
                .font_weight(FontWeight::BOLD)
                .text_color(text_color)
                .when(editing, |d| d.bg(c(INSET)))
                .child(show),
            FieldStyle::Input => base
                .w_full()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .bg(c(INSET))
                .border_1()
                .border_color(if editing { c(ACCENT) } else { c(BORDER) })
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text_color)
                .child(show),
            FieldStyle::Hex => base
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(10.0))
                .bg(c(INSET))
                .border_1()
                .border_color(if editing { c(ACCENT) } else { c(BORDER) })
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(show),
        };
        if editing {
            base = base.child(
                div()
                    .w(px(1.5))
                    .h(px(16.0))
                    .ml(px(1.0))
                    .bg(c(ACCENT)),
            );
        }
        base
    }

    // ---------- root view ----------

    fn header(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut tabs = seg_group();
        for screen in Screen::ALL {
            let active = self.state.started && self.screen == screen;
            tabs = tabs.child(
                seg_item(format!("tab-{}", screen.tab()), screen.tab(), active).on_click(
                    cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _window, cx| {
                        if this.screen != screen {
                            this.anim_seq += 1;
                        }
                        this.cancel_capture(cx);
                        this.editing = None;
                        this.open_picker = None;
                        this.open_chip = None;
                        this.screen = screen;
                        this.edit(cx, |s| s.started = true);
                    }),
                ),
            );
        }

        let logo = div()
            .id("logo")
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _window, cx| {
                this.cancel_capture(cx);
                this.editing = None;
                this.open_picker = None;
                this.open_chip = None;
                this.edit(cx, |s| s.started = false);
            }))
            .child(
                div()
                    .size(px(34.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(11.0))
                    .bg(c(0x1b1c20))
                    .border_1()
                    .border_color(c(BORDER))
                    .text_size(px(16.0))
                    .font_weight(FontWeight::BOLD)
                    .child("N")
                    .with_animation(
                        ElementId::Name(SharedString::from("logo-in")),
                        Animation::new(Duration::from_millis(360)).with_easing(ease_out_quad),
                        |el, delta| el.opacity(delta),
                    ),
            )
            .child(
                div()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::BOLD)
                    .child("Noraway"),
            );

        let win_btn = |id: &'static str, area: WindowControlArea, glyph: &'static str, close: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .window_control_area(area)
                .size(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.0))
                .text_size(px(12.0))
                .text_color(c(MUTED))
                .cursor_pointer()
                .when(close, |d| d.hover(|s| s.bg(c(0x7c2a2a)).text_color(c(TEXT))))
                .when(!close, |d| d.hover(|s| s.bg(c(HOVER)).text_color(c(TEXT))))
                .child(glyph)
                .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, window, _cx| match area {
                    WindowControlArea::Close => {
                        if this.state.tray.close_to_tray && crate::platform::tray_supported() {
                            this.save_now();
                            crate::platform::tray_hide();
                        } else {
                            window.remove_window();
                        }
                    }
                    WindowControlArea::Max => window.zoom_window(),
                    WindowControlArea::Min => window.minimize_window(),
                    WindowControlArea::Drag => {}
                }))
        };

        // The top bar keeps the earlier layout: logo and tabs on the left with
        // the same sizes and spacing, the update/admin chip and the window
        // buttons on the right. Only the empty space between the tabs and the
        // right-hand buttons is a window drag area. On Windows a Drag area
        // answers the hit test with HTCAPTION, so any button inside a Drag area
        // would get no clicks.
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(64.0))
            .px(px(22.0))
            .flex_shrink_0()
            .child(div().flex().flex_row().flex_1().items_center().gap(px(18.0)).child(logo).child(tabs))
            .child(
                div()
                    .id("titlebar-drag")
                    .flex_1()
                    .h_full()
                    .min_w(px(12.0))
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(10.0))
                    .mr(px(6.0))
                    .child(self.header_update_chip(cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(4.0))
                    .child(win_btn("win-min", WindowControlArea::Min, "–", false, cx))
                    .child(win_btn("win-max", WindowControlArea::Max, "□", false, cx))
                    .child(win_btn("win-close", WindowControlArea::Close, "✕", true, cx)),
            )
            .into_any_element()
    }

    fn toast_element(&self) -> AnyElement {
        let Some((seq, text)) = &self.toast else {
            return div().into_any_element();
        };
        div()
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(26.0))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("toast-pill")
                    .px(px(18.0))
                    .py(px(10.0))
                    .rounded(px(999.0))
                    .bg(c(ACCENT))
                    .text_color(c(ACCENT_INK))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::BOLD)
                    .shadow_lg()
                    .child(text.clone())
                    .with_animation(
                        ElementId::Name(SharedString::from(format!("toast-in-{seq}"))),
                        Animation::new(Duration::from_millis(200)).with_easing(ease_out_quad),
                        |el, delta| el.opacity(delta).mt(px(10.0 * (1.0 - delta))),
                    ),
            )
            .into_any_element()
    }

    /// Invisible canvas that listens for window mouse moves while a slider is dragged.
    fn drag_listener(&self, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity();
        canvas(
            |_, _, _| {},
            move |_, _, window, cx| {
                let e = entity.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Bubble && ev.dragging() {
                        let _ = e.update(cx, |app: &mut NorawayApp, cx| app.drag_to(ev.position.x, cx));
                    }
                });
                let e = entity.clone();
                window.on_mouse_event(move |_ev: &MouseUpEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Bubble {
                        let _ = e.update(cx, |app: &mut NorawayApp, cx| app.end_drag(cx));
                    }
                });
            },
        )
        .into_any_element()
    }

    fn start_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let name = self.state.profile_name.clone();
        let art = div()
            .flex()
            .flex_col()
            .justify_between()
            .w(px(300.0))
            .flex_shrink_0()
            .p(px(28.0))
            .bg(c(0x111216))
            .border_r_1()
            .border_color(c(BORDER_SOFT))
            .child(label("GAME MACROS · INPUT SPEED"))
            .child(
                div()
                    .flex()
                    .justify_center()
                    .text_size(px(150.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(0x22242b))
                    .child("N"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().text_size(px(16.0)).font_weight(FontWeight::BOLD).child("Noraway"))
                    .child(div().text_size(px(11.5)).text_color(c(DIM)).child("Rust edition · GPUI")),
            );

        let welcome = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(18.0))
            .rounded(px(14.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .child(div().text_size(px(18.0)).font_weight(FontWeight::BOLD).child("Welcome back"))
            .child(muted("Your profile stays on this PC. Press Unlock & start to go on."))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(label("PLAYER"))
                    .child(self.field(cx, Field::PlayerName, FieldStyle::Input, "Your name")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(label("VALID UNTIL"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child("Never expires"))
                            .child(badge("FREE · OFFLINE", GOOD)),
                    ),
            );

        let unlock = btn_primary("unlock-btn", "Unlock & start")
            .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _window, cx| {
                if this.state.profile_name.trim().is_empty() {
                    this.toast(cx, "Enter a player name first.");
                    return;
                }
                this.editing = None;
                this.screen = Screen::Bindings;
                this.edit(cx, |s| s.started = true);
                let name = this.state.profile_name.trim().to_string();
                this.toast(cx, format!("Welcome back, {name}."));
            }));
        let another = btn_ghost("another-name-btn", "Use another name").on_click(
            cx.listener(|this: &mut NorawayApp, _: &ClickEvent, window, cx| {
                this.edit_text.clear();
                this.editing = Some(Field::PlayerName);
                window.focus(&this.input_focus, cx);
                let _ = &this.state.profile_name;
                cx.notify();
            }),
        );
        let update_notice = div()
            .mt(px(4.0))
            .p(px(14.0))
            .rounded(px(12.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .child(self.update_notice(cx, "start-update"));
        let admin_notice = if updates::admin_supported() {
            div()
                .p(px(14.0))
                .rounded(px(12.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .child(self.admin_notice(cx, "start"))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .flex()
            .justify_center()
            .pt(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .max_w(px(1000.0))
                    .rounded(px(24.0))
                    .bg(c(CARD))
                    .border_1()
                    .border_color(c(BORDER))
                    .overflow_hidden()
                    .child(art)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1().min_w(px(0.0))
                            .gap(px(16.0))
                            .p(px(36.0))
                            .child(label("OFFLINE · NO KEY · NO ACCOUNT"))
                            .child(
                                div()
                                    .text_size(px(54.0))
                                    .font_weight(FontWeight::BOLD)
                                    .line_height(px(58.0))
                                    .child("Noraway"),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .text_color(c(MUTED))
                                    .line_height(px(21.0))
                                    .child("Macros, controller key fallbacks, input speed, mouse tools, crosshairs and a game optimizer — in one small native Windows app."),
                            )
                            .child(welcome)
                            .child(div().flex().items_center().gap(px(10.0)).child(unlock).child(another))
                            .child(update_notice)
                            .child(admin_notice)
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(DIM))
                                    .child("Welcome back? Keep your name and press Unlock & start. Saved on this PC only."),
                            ),
                    ),
            )
            .into_any_element()
    }
}

impl Render for NorawayApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body: AnyElement = if !self.state.started {
            self.start_screen(cx)
        } else {
            let screen_body: AnyElement = match self.screen {
                Screen::Bindings => self.bindings_screen(cx),
                Screen::Fortnite => self.fortnite_screen(cx),
                Screen::Controller => self.controller_screen(cx),
                Screen::Speed => self.speed_screen(cx),
                Screen::Optimizer => {
                    let screen = self.optimizer_screen(cx);
                    let admin = self.admin_card(cx, "optimizer");
                    div().flex().flex_col().gap(px(16.0)).child(admin).child(screen).into_any_element()
                }
                Screen::Mouse => self.mouse_screen(cx),
                Screen::Crosshair => self.crosshair_screen(cx),
                Screen::Appearance => {
                    let screen = self.appearance_screen(cx);
                    let update = self.update_card(cx);
                    let admin = self.admin_card(cx, "theme");
                    let profiles = self.profiles_card(cx);
                    let backup = self.backup_card(cx);
                    let tray = self.tray_card(cx);
                    let diag = self.diagnostics_card(cx);
                    div()
                        .flex()
                        .flex_col()
                        .child(update)
                        .child(div().mt(px(16.0)).child(admin))
                        .child(div().mt(px(16.0)).child(profiles))
                        .child(div().mt(px(16.0)).child(backup))
                        .child(div().mt(px(16.0)).child(tray))
                        .child(div().mt(px(16.0)).child(diag))
                        .child(div().mt(px(16.0)).child(screen))
                        .into_any_element()
                }
            };
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.0))
                .child(self.tour_card(cx))
                .child(screen_body)
                .into_any_element()
        };
        let toast = self.toast_element();
        let listener = self.drag_listener(cx);
        let animate = self.state.theme.animations;
        let anim_key = format!("screen-{}-{}", self.screen.tab(), self.anim_seq);
        let content = div()
            .id("content")
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .overflow_y_scroll()
            .px(px(22.0))
            .pb(px(26.0))
            .pt(px(4.0));
        let framed = if animate {
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.0))
                .child(body)
                .with_animation(
                    ElementId::Name(SharedString::from(anim_key)),
                    Animation::new(Duration::from_millis(190)).with_easing(ease_out_quad),
                    |el, delta| el.opacity(delta).mt(px(8.0 * (1.0 - delta))),
                )
                .into_any_element()
        } else {
            body
        };
        // Keep every screen at its design width and centre it when the window
        // is wider (for example maximised), so cards and columns do not stretch.
        let content = content
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .min_w(px(0.0))
                    .max_w(px(CONTENT_MAX_W))
                    .child(framed),
            )
            .into_any_element();
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(c(BG))
            .text_color(c(TEXT))
            .text_size(px(13.5))
            .font_family("Segoe UI")
            .overflow_hidden()
            .child(self.header(cx))
            .child(self.update_banner(cx))
            .child(content)
            .child(div().size(px(0.0)).child(listener))
            .child(toast)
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

/// Stable hash of an action id, used to refer to an action from a slider.
pub fn hash_id(id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

/// Format a float without a trailing ".0".
pub fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.001 {
        format!("{:.0}", v.round())
    } else {
        format!("{v:.1}")
    }
}
