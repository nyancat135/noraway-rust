//! Fortnite screen: the preset library with quick switches.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::describe_trigger;
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::{NorawayApp, Screen};

impl NorawayApp {
    pub fn fortnite_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let presets = self.state.presets.clone();
        let host = self.shared.host.clone();
        let host_enabled = host.enabled;
        let enabled = presets.iter().filter(|p| p.enabled).count();
        let included = presets.iter().filter(|p| p.enabled && p.include_in_playback).count();

        let stat = |title: &'static str, value: String| {
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .px(px(16.0))
                .py(px(10.0))
                .rounded(px(12.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .child(label(title))
                .child(div().text_size(px(21.0)).font_weight(FontWeight::BOLD).child(value))
        };

        let start_btn = btn_primary("fn-start", "▶ Start selected macros").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let n = this.state.presets.iter().filter(|p| p.enabled && p.include_in_playback).count();
            this.runtime.send(crate::runtime::Command::StartSelected);
            if n > 0 {
                this.toast(cx, format!("Started {n} preset{}.", if n == 1 { "" } else { "s" }));
            } else {
                this.toast(cx, "Nothing started. See Bindings for the message.");
            }
        }));
        let enable_btn = if host_enabled {
            btn_ghost("fn-toggle", "Disable macros")
        } else {
            btn_primary("fn-toggle", "Enable macros")
        }
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            this.set_macros_enabled(cx, !host_enabled);
        }));

        let head = card().child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(20.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .flex_1().min_w(px(0.0))
                        .child(label("PRESET LIBRARY"))
                        .child(h1("Fortnite"))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(c(MUTED))
                                .line_height(px(18.0))
                                .child("Nine presets for edits, builds and movement. Each one sends keyboard and mouse input with the system input API (SendInput on Windows, uinput on Linux). Open Bindings to edit a preset, its trigger or its sequence."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(10.0))
                        .flex_shrink_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(stat("ENABLED", enabled.to_string()))
                                .child(stat("IN PLAYBACK", included.to_string()))
                                .child(stat("RUNNING", host.running.len().to_string())),
                        )
                        .child(div().flex().items_center().gap(px(8.0)).child(start_btn).child(enable_btn))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(dot(if host_enabled { GOOD } else { DIM }, 7.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(if host_enabled { "Macros enabled" } else { "Macros disabled" }),
                                )
                                .child(div().text_size(px(11.5)).text_color(c(DIM)).child("· F10 stops all macros")),
                        ),
                ),
        );

        let mut grid = div().flex().flex_row().flex_wrap().gap(px(14.0)).mt(px(16.0));
        for p in &presets {
            let actions = self
                .state
                .sequences
                .iter()
                .find(|s| s.id == p.sequence_id)
                .map(|s| s.actions.iter().filter(|a| !a.is_delay()).count())
                .unwrap_or(0);
            let running = self.host_running(&format!("preset:{}", p.id));
            let pid = p.id.clone();
            let include_pid = p.id.clone();
            let open_pid = p.id.clone();
            let kb = &p.game_buttons.keyboard;
            let bind_text = format!(
                "{} / {} / {}",
                if kb.edit.is_empty() { "—" } else { &kb.edit },
                if kb.select.is_empty() { "—" } else { &kb.select },
                if kb.confirm.is_empty() { "—" } else { &kb.confirm }
            );
            let trigger_chip = if p.trigger.code.is_empty() {
                chip("No trigger").text_color(c(DIM))
            } else {
                chip(describe_trigger(&p.trigger))
            };

            let card_el = card()
                .w(px(420.0))
                .p(px(18.0))
                .gap(px(0.0))
                .when(!p.enabled, |d| d.opacity(0.72))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(div().text_size(px(17.0)).font_weight(FontWeight::BOLD).child(p.name.clone()))
                        .child(trigger_chip),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(10.0))
                        .mt(px(7.0))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(MUTED))
                        .child(p.playback.label().to_uppercase())
                        .child(format!("{actions} actions"))
                        .child(format!("{} ms hold", p.button_hold_ms))
                        .when(running, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_color(c(GOOD))
                                    .child(dot(GOOD, 6.0))
                                    .child("RUNNING"),
                            )
                        }),
                )
                .when(p.hold_until_release, |d| {
                    d.child(
                        div()
                            .mt(px(8.0))
                            .text_size(px(11.5))
                            .text_color(c(ACCENT))
                            .line_height(px(16.0))
                            .child("Hold the trigger to drag. Keys stay down while you hold. Let go to stop."),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .mt(px(12.0))
                        .p(px(11.0))
                        .rounded(px(11.0))
                        .bg(c(INSET))
                        .border_1()
                        .border_color(c(BORDER_SOFT))
                        .child(label("KEYBOARD"))
                        .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(bind_text)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(18.0))
                        .mt(px(14.0))
                        .child(
                            toggle(format!("fn-enabled-{}", p.id), "Enabled", None, p.enabled).on_click(
                                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                    let pid = pid.clone();
                                    this.update_preset(&pid, cx, |p| p.enabled = !p.enabled);
                                }),
                            ),
                        )
                        .child(
                            toggle(format!("fn-include-{}", p.id), "In playback", None, p.include_in_playback).on_click(
                                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                    let pid = include_pid.clone();
                                    this.update_preset(&pid, cx, |p| p.include_in_playback = !p.include_in_playback);
                                }),
                            ),
                        ),
                )
                .child(
                    btn_ghost(format!("fn-open-{}", p.id), "Open in Bindings")
                        .w_full()
                        .mt(px(14.0))
                        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let pid = open_pid.clone();
                            this.cancel_capture(cx);
                            this.editing = None;
                            this.open_picker = None;
                            this.screen = Screen::Bindings;
                            this.edit(cx, move |s| {
                                s.started = true;
                                s.ui.selected_preset_id = pid;
                            });
                        })),
                );
            grid = grid.child(card_el);
        }

        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.0))
            .child(head)
            .child(grid)
            .child(
                div().mt(px(16.0)).child(note_box(
                    "Macros in online games can break game rules. Use them at your own risk. Noraway does not read game memory, inject code, or automate aiming.",
                    WARN,
                )),
            )
            .into_any_element()
    }
}
