//! Controller screen: Xbox / PlayStation / Switch pictures with clickable
//! buttons, bindings that send keyboard fallback keys, and the macro editor.

use gpui::prelude::*;
use gpui::*;
use noraway_core::presets::create_controller_binding;
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::{pads, Field, FieldStyle, NorawayApp, SliderId};

impl NorawayApp {
    /// Return the binding for the selected controller button, creating a fresh one when needed.
    pub fn ensure_binding(&mut self, cx: &mut Context<Self>) -> Option<ControllerBinding> {
        let selected = self.state.ui.controller_button;
        if let Some(b) = self.state.controller_bindings.iter().find(|b| b.button == selected) {
            return Some(b.clone());
        }
        let label = pads::btn_label(self.state.ui.controller_tab, selected);
        let (binding, seq) = create_controller_binding(selected, &format!("{label} macro"));
        let b = binding.clone();
        self.edit(cx, |s| {
            s.sequences.push(seq);
            s.controller_bindings.push(binding);
        });
        Some(b)
    }

    fn delete_binding(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(b) = self.state.controller_bindings.iter().find(|b| b.id == id).cloned() else {
            return;
        };
        self.edit(cx, |s| {
            s.controller_bindings.retain(|b| b.id != id);
            s.sequences.retain(|q| q.id != b.sequence_id);
        });
        self.edit_sequence_id = None;
        self.toast(cx, format!("{} removed.", b.name));
    }

    fn hotspot(&self, cx: &mut Context<Self>, layout: BindTab, b: PadButton, selected: PadButton) -> Stateful<Div> {
        let (x, y, w, h, rect) = pads::hotspot(layout, b);
        let is_sel = selected == b;
        div()
            .id(format!("hot-{}-{}", pads::layout_title(layout), b.key()))
            .absolute()
            .left(relative(x / 100.0))
            .top(relative(y / 100.0))
            .w(relative(w / 100.0))
            .h(relative(h / 100.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(if rect { px(6.0) } else { px(999.0) })
            .border_1()
            .border_color(if is_sel { c(ACCENT) } else { ca(ACCENT, 0.0) })
            .bg(if is_sel { ca(ACCENT, 0.30) } else { ca(ACCENT, 0.0) })
            .hover(|s| s.bg(ca(ACCENT, 0.18)).border_color(ca(ACCENT, 0.6)))
            .cursor_pointer()
            .text_size(px(9.0))
            .font_weight(FontWeight::BOLD)
            .text_color(c(ACCENT))
            .child(pads::btn_label(layout, b))
            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.edit(cx, |s| s.ui.controller_button = b);
            }))
    }

    pub fn controller_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.state.ui.controller_tab;
        let layout: BindTab = match tab {
            BindTab::Playstation => BindTab::Playstation,
            BindTab::Switch => BindTab::Switch,
            _ => BindTab::Xbox,
        };
        let selected = self.state.ui.controller_button;
        let sel_label = pads::btn_label(layout, selected);
        let gamepads = self.shared.gamepads.clone();
        let host_enabled = self.shared.host.enabled;
        let existing = self.state.controller_bindings.iter().find(|b| b.button == selected).cloned();
        let bindings = self.state.controller_bindings.clone();
        let pad_capturing = self.pad_capture;

        // The sequence editor edits the binding of the selected controller button.
        self.edit_sequence_id = existing.as_ref().map(|b| b.sequence_id.clone());

        // ----- picture with hotspots -----
        let mut picture = div()
            .relative()
            .w_full()
            .max_w(px(660.0))
            .aspect_ratio(660.0 / 491.0)
            .flex_shrink_0()
            .child(img(pads::picture(layout)).absolute().top(px(0.0)).left(px(0.0)).w_full().h_full());
        for b in pads::ORDER {
            picture = picture.child(self.hotspot(cx, layout, b, selected));
        }

        let mut tabs_seg = seg_group();
        for t in [BindTab::Playstation, BindTab::Xbox, BindTab::Switch, BindTab::All] {
            tabs_seg = tabs_seg.child(seg_item(format!("pad-tab-{}", t.label()), t.label(), tab == t).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.editing = None;
                    this.open_picker = None;
                    this.edit(cx, |s| s.ui.controller_tab = t);
                }),
            ));
        }

        let left_head = div()
            .flex()
            .items_center()
            .justify_between()
            .child(h2("Controller"))
            .child(tabs_seg);

        let mut left_card = card().flex_1().min_w(px(0.0)).child(left_head).child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .mt(px(12.0))
                .child(picture)
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(DIM))
                        .text_center()
                        .child("Click a button on the controller to bind it. Picture: original Noraway artwork, generated for this app (own work, free to use)."),
                ),
        );

        let left_more: AnyElement = if tab == BindTab::All {
            let mut table = div().flex().flex_col().gap(px(2.0)).mt(px(12.0));
            let head = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(4.0))
                .child(div().w(px(84.0)).child(label("XBOX")))
                .child(div().w(px(110.0)).child(label("PLAYSTATION")))
                .child(div().w(px(110.0)).child(label("SWITCH")))
                .child(div().flex_1().child(label("SELECTED")));
            table = table.child(head);
            for b in PadButton::ALL {
                let sel = b == selected;
                table = table.child(
                    div()
                        .id(format!("allbind-{}", b.key()))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(9.0))
                        .cursor_pointer()
                        .when(sel, |d| d.bg(c(0x23242b)))
                        .hover(|s| s.bg(c(HOVER)))
                        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            this.edit(cx, |s| s.ui.controller_button = b);
                        }))
                        .child(div().w(px(84.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(pads::btn_label(BindTab::Xbox, b)))
                        .child(div().w(px(110.0)).text_size(px(12.0)).child(pads::btn_label(BindTab::Playstation, b)))
                        .child(div().w(px(110.0)).text_size(px(12.0)).child(pads::btn_label(BindTab::Switch, b)))
                        .child(div().flex_1().min_w(px(0.0)).text_size(px(12.0)).text_color(c(MUTED)).child(pads::name(BindTab::Xbox, b))),
                );
            }
            left_card = left_card.child(table);
            div().into_any_element()
        } else {
            div().into_any_element()
        };

        let connected_text = if gamepads.pads.is_empty() {
            "Not connected".to_string()
        } else {
            gamepads.pads.join(" · ")
        };
        let cap_label = if pad_capturing { "Press a button on your controller…" } else { "Set trigger" };
        let cap_btn = btn_ghost("pad-set-trigger", cap_label).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            this.pad_capture = !this.pad_capture;
            if let Ok(mut s) = this.runtime.shared.lock() {
                s.pad_capture = this.pad_capture;
            }
            cx.notify();
        }));
        let toggle_label = if host_enabled { "Disable macros" } else { "Enable macros" };
        let toggle_btn = if host_enabled { btn_ghost("pad-toggle", toggle_label) } else { btn_primary("pad-toggle", toggle_label) }.on_click(
            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.set_macros_enabled(cx, !host_enabled);
            }),
        );
        let selected_chip = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(label("SELECTED BUTTON"))
            .child(chip(format!("{} · {}", if tab == BindTab::All { "Xbox" } else { pads::layout_title(tab) }, sel_label)));
        let connection = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(dot(if gamepads.pads.is_empty() { DIM } else { GOOD }, 7.0))
            .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(connected_text));
        let connection_hint: AnyElement = if gamepads.pads.is_empty() {
            div()
                .text_size(px(11.5))
                .text_color(c(DIM))
                .line_height(px(17.0))
                .child("Connect an Xbox-compatible controller by USB or Bluetooth and press a button. On Windows Noraway reads controllers through XInput (xinput1_4.dll); on Linux it reads gamepad buttons from the kernel input devices (/dev/input). A PlayStation or Switch pad needs a tool like DS4Windows or Steam Input to appear as an Xbox controller on Windows.")
                .into_any_element()
        } else {
            div()
                .text_size(px(11.5))
                .text_color(c(DIM))
                .child("Playing through XInput. Button presses start the binding of the matching pad button.")
                .into_any_element()
        };

        let mut binding_list = div().flex().flex_col().gap(px(4.0)).w_full();
        for b in &bindings {
            let bid = b.id.clone();
            let bid2 = b.id.clone();
            let button = b.button;
            let sel = button == selected;
            let meta = if b.playback == ControllerBindingMode::Repeat {
                format!("Repeat · {} ms", b.repeat_gap_ms)
            } else {
                "Once".to_string()
            };
            binding_list = binding_list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .p(px(6.0))
                    .pl(px(9.0))
                    .rounded(px(10.0))
                    .border_1()
                    .when(sel, |d| d.bg(c(0x23242b)).border_color(c(0x36373f)))
                    .when(!sel, |d| d.border_color(clear()))
                    .child(
                        div()
                            .id(format!("binding-row-{}", b.id))
                            .flex()
                            .flex_1().min_w(px(0.0))
                            .items_center()
                            .gap(px(9.0))
                            .cursor_pointer()
                            .overflow_hidden()
                            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                this.edit(cx, |s| s.ui.controller_button = button);
                            }))
                            .child(chip(pads::name(BindTab::Xbox, b.button)))
                            .child(div().flex_1().min_w(px(0.0)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).truncate().child(b.name.clone()))
                            .child(div().text_size(px(11.0)).text_color(c(DIM)).whitespace_nowrap().child(meta)),
                    )
                    .child(
                        btn_small(format!("binding-del-{bid}"), "✕", true)
                            .text_color(c(DANGER))
                            .border_color(ca(DANGER, 0.3))
                            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                let bid2 = bid2.clone();
                                this.delete_binding(&bid2, cx);
                            })),
                    ),
            );
        }

        let left_card = left_card
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(9.0))
                    .mt(px(14.0))
                    .pt(px(14.0))
                    .border_t_1()
                    .border_color(c(BORDER_SOFT))
                    .w_full()
                    .child(div().flex().items_center().justify_between().child(selected_chip).child(toggle_btn))
                    .child(connection)
                    .child(connection_hint)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(cap_btn)
                            .child(badge(format!("{} bindings", bindings.len()), MUTED)),
                    )
                    .when(!bindings.is_empty(), |d| d.child(binding_list)),
            )
            .child(left_more);

        // ----- macro editor -----
        let name_field = self.field(cx, Field::BindingName, FieldStyle::Input, "Macro name");
        let playback = existing.as_ref().map(|b| b.playback).unwrap_or(ControllerBindingMode::Once);
        let mut pb_seg = seg_group();
        for mode in [ControllerBindingMode::Once, ControllerBindingMode::Repeat] {
            pb_seg = pb_seg.child(seg_item(format!("pad-pb-{}", mode.label()), mode.label(), playback == mode).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.ensure_binding(cx);
                    let button = this.state.ui.controller_button;
                    this.edit(cx, |s| {
                        if let Some(b) = s.controller_bindings.iter_mut().find(|b| b.button == button) {
                            b.playback = mode;
                        }
                    });
                }),
            ));
        }
        let gap_slider = self.slider(cx, SliderId::PadGap, "Repeat gap");
        let actions_count = existing
            .as_ref()
            .and_then(|b| self.state.sequences.iter().find(|q| q.id == b.sequence_id))
            .map(|q| q.actions.len())
            .unwrap_or(0);
        let saver = btn_primary("pad-save", "✓ Save binding").on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            if let Some(_b) = this.ensure_binding(cx) {
                let saved_label = pads::btn_label(this.state.ui.controller_tab, this.state.ui.controller_button);
                this.toast(cx, format!("Saved binding for {saved_label}"));
            }
        }));
        let editor = card()
            .w(px(480.0))
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Macro editor"))
                    .child(badge(
                        format!("{sel_label} · {}", if existing.is_some() { "saved" } else { "new" }),
                        if existing.is_some() { GOOD } else { MUTED },
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .mt(px(12.0))
                    .child(label("MACRO NAME"))
                    .child(name_field),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap(px(14.0))
                    .mt(px(12.0))
                    .child(div().flex().flex_col().gap(px(5.0)).child(label("PLAYBACK")).child(pb_seg))
                    .child(div().flex().flex_col().gap(px(5.0)).flex_1().min_w(px(0.0)).child(label("REPEAT GAP")).child(gap_slider)),
            )
            .child(section("Sequence", Some(format!("{actions_count} actions"))))
            .child(self.sequence_editor(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .mt(px(14.0))
                    .child(saver)
                    .child(
                        div()
                            .flex_1().min_w(px(0.0))
                            .text_size(px(11.5))
                            .text_color(c(DIM))
                            .line_height(px(16.0))
                            .child("Once: one run per press. Repeat: press to start, press again to stop."),
                    ),
            )
            .child(
                div()
                    .mt(px(10.0))
                    .text_size(px(11.5))
                    .text_color(c(DIM))
                    .line_height(px(17.0))
                    .child("Noraway plays controller macros as keyboard and mouse input. A Pad action sends the keyboard key shown next to it, because the input API cannot press controller buttons."),
            );

        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .w_full()
            .min_w(px(0.0))
            .child(left_card)
            .child(editor)
            .into_any_element()
    }
}
