//! Editable fields and sliders used by the PC screens.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::*;

use super::theme::*;
use super::welcome::WelcomePhase;
use super::widgets::*;
use super::{fmt_num, FieldStyle, NorawayApp, ThemeColorSlot, NAME_MAX};

/// Text fields that can be edited in place.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    /// Name on the welcome screen and the name card (a draft, saved on confirm).
    PlayerName,
    MouseName,
    Hex,
    ThemeColor(ThemeColorSlot),
    /// Name field for "Save current as profile" on the Theme tab.
    ProfileDraft,
    /// Crosshair share code field on the Crosshair screen.
    ShareCode,
    /// Theme share code field on the Theme screen.
    ThemeShareCode,
    /// Hand-added game form on the Optimizer screen: name, exe and folder.
    ManualName,
    ManualExe,
    ManualFolder,
    /// Aim converter on the Tools tab: mouse DPI and in-game sensitivity.
    AimDpi,
    AimSens,
}

/// Sliders that can be dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderId {
    DotSize,
    ArmTop,
    ArmBottom,
    ArmLeft,
    ArmRight,
    Thickness,
    Gap,
    OutlineThickness,
    Opacity,
    OutlineOpacity,
    DotOpacity,
    Rotation,
    Scale,
    SeeThrough,
}

impl NorawayApp {
    // ---------- text fields ----------

    fn field_text(&self, field: &Field) -> Option<String> {
        match field {
            Field::PlayerName => Some(self.name_draft.clone()),
            Field::MouseName => Some(self.state.mouse.device_name.clone()),
            Field::Hex => Some(self.effective_crosshair().color),
            Field::ThemeColor(slot) => Some(slot.get(&self.state.theme.custom)),
            Field::ProfileDraft => Some(self.profile_draft.clone()),
            Field::ShareCode => Some(self.share_draft.clone()),
            Field::ThemeShareCode => Some(self.theme_share_draft.clone()),
            Field::ManualName => Some(self.manual_name.clone()),
            Field::ManualExe => Some(self.manual_exe.clone()),
            Field::ManualFolder => Some(self.manual_folder.clone()),
            Field::AimDpi => Some(self.state.tools.aim_dpi.to_string()),
            Field::AimSens => Some(noraway_core::tools::format_sens(self.state.tools.aim_sens, false)),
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
                // On the welcome screen, Enter confirms the name.
                let welcome_enter = key == "enter"
                    && field == Field::PlayerName
                    && !self.state.started
                    && matches!(self.welcome_phase, WelcomePhase::Name);
                if welcome_enter {
                    if !self.submit_welcome(cx) {
                        cx.notify();
                    }
                    return;
                }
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
                if field == Field::ShareCode || field == Field::ThemeShareCode {
                    self.edit_text.retain(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/' | '='));
                }
                // The aim converter takes a whole DPI number and a decimal sensitivity.
                if field == Field::AimDpi {
                    self.edit_text.retain(|c| c.is_ascii_digit());
                }
                if field == Field::AimSens {
                    self.edit_text.retain(|c| c.is_ascii_digit() || c == '.');
                }
                let limit = match field {
                    Field::PlayerName => NAME_MAX,
                    Field::MouseName => 40,
                    Field::ProfileDraft => 32,
                    Field::ShareCode => 600,
                    Field::ThemeShareCode => 600,
                    Field::ManualName => 48,
                    Field::ManualExe => 80,
                    Field::ManualFolder => 260,
                    Field::AimDpi => 5,
                    Field::AimSens => 7,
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
                self.name_draft = text.to_string();
                if !text.trim().is_empty() {
                    self.name_error = false;
                }
                cx.notify();
            }
            Field::MouseName => {
                self.edit(cx, |s| s.mouse.device_name = text.to_string());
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
            Field::ThemeShareCode => {
                self.theme_share_draft = text.to_string();
                cx.notify();
            }
            Field::ManualName => {
                self.manual_name = text.to_string();
                cx.notify();
            }
            Field::ManualExe => {
                self.manual_exe = text.to_string();
                cx.notify();
            }
            Field::ManualFolder => {
                self.manual_folder = text.to_string();
                cx.notify();
            }
            Field::AimDpi => {
                if let Ok(v) = text.parse::<u32>() {
                    if (noraway_core::tools::AIM_DPI_MIN..=noraway_core::tools::AIM_DPI_MAX).contains(&v) {
                        self.edit(cx, |s| s.tools.aim_dpi = v);
                    }
                }
                cx.notify();
            }
            Field::AimSens => {
                if let Ok(v) = text.parse::<f32>() {
                    if v.is_finite()
                        && v >= noraway_core::tools::AIM_SENS_MIN
                        && v <= noraway_core::tools::AIM_SENS_MAX
                    {
                        self.edit(cx, |s| s.tools.aim_sens = v);
                    }
                }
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
            SliderId::DotSize => (cfg.dot_size, 1.0, 20.0),
            SliderId::ArmTop => (cfg.arm_top, 0.0, 60.0),
            SliderId::ArmBottom => (cfg.arm_bottom, 0.0, 60.0),
            SliderId::ArmLeft => (cfg.arm_left, 0.0, 60.0),
            SliderId::ArmRight => (cfg.arm_right, 0.0, 60.0),
            SliderId::Thickness => (cfg.thickness, 1.0, 12.0),
            SliderId::Gap => (cfg.gap, 0.0, 40.0),
            SliderId::OutlineThickness => (cfg.outline_thickness, 0.5, 6.0),
            SliderId::Opacity => (cfg.opacity * 100.0, 0.0, 100.0),
            SliderId::OutlineOpacity => (cfg.outline_opacity * 100.0, 0.0, 100.0),
            SliderId::DotOpacity => (cfg.dot_opacity * 100.0, 0.0, 100.0),
            SliderId::Rotation => (cfg.rotation, 0.0, 360.0),
            SliderId::Scale => (cfg.scale, 0.5, 3.0),
            SliderId::SeeThrough => (self.state.theme.see_through * 100.0, 0.0, 100.0),
        }
    }

    pub fn slider_label(&self, id: SliderId) -> String {
        let (value, _, _) = self.slider_range(id);
        match id {
            SliderId::Opacity | SliderId::OutlineOpacity | SliderId::DotOpacity | SliderId::SeeThrough => {
                format!("{}%", value.round() as i64)
            }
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
        {
            {
                let v = match id {
                    SliderId::DotSize => (raw * 2.0).round() / 2.0,
                    SliderId::Thickness | SliderId::Gap | SliderId::OutlineThickness => (raw * 2.0).round() / 2.0,
                    SliderId::Opacity | SliderId::OutlineOpacity | SliderId::DotOpacity | SliderId::SeeThrough => {
                        raw.round() / 100.0
                    }
                    SliderId::Rotation | SliderId::ArmTop | SliderId::ArmBottom | SliderId::ArmLeft | SliderId::ArmRight => raw.round(),
                    SliderId::Scale => (raw * 20.0).round() / 20.0,
                };
                if id == SliderId::SeeThrough {
                    self.edit(cx, |s| s.theme.see_through = v);
                    return;
                }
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
                    SliderId::OutlineOpacity => cfg.outline_opacity = v,
                    SliderId::DotOpacity => cfg.dot_opacity = v,
                    SliderId::Rotation => cfg.rotation = v,
                    SliderId::Scale => cfg.scale = v,
                    SliderId::SeeThrough => {}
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
}
