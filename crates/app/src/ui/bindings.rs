//! Bindings screen: preset list on the left, editor for the selected preset on the right.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::describe_trigger;
use noraway_core::keymap::TOGGLE_KEY_CHOICES;
use noraway_core::presets::{create_preset, unique_preset_name};
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::{Field, FieldStyle, NorawayApp, SliderId};

impl NorawayApp {
    pub fn selected_preset(&self) -> Option<&Preset> {
        self.state
            .presets
            .iter()
            .find(|p| p.id == self.state.ui.selected_preset_id)
            .or_else(|| self.state.presets.first())
    }

    pub fn update_preset(&mut self, id: &str, cx: &mut Context<Self>, f: impl FnOnce(&mut Preset)) {
        let id = id.to_string();
        self.edit(cx, |s| {
            if let Some(p) = s.presets.iter_mut().find(|p| p.id == id) {
                f(p);
            }
        });
    }

    pub fn set_macros_enabled(&mut self, cx: &mut Context<Self>, on: bool) {
        self.edit(cx, |s| s.macros_enabled = on);
        self.runtime.send(crate::runtime::Command::SetEnabled(on));
    }

    fn add_preset(&mut self, cx: &mut Context<Self>) {
        let (preset, seq) = create_preset(&self.state);
        let name = unique_preset_name(&self.state, "New preset");
        let id = preset.id.clone();
        self.edit(cx, |s| {
            let mut p = preset;
            p.name = name;
            s.sequences.push(seq);
            s.presets.push(p);
            s.ui.selected_preset_id = id;
        });
        self.editing = None;
        self.seq_open = true;
    }

    fn delete_preset(&mut self, cx: &mut Context<Self>) {
        if self.state.presets.len() <= 1 {
            self.toast(cx, "Keep at least one preset.");
            return;
        }
        let Some(cur) = self.selected_preset().cloned() else {
            return;
        };
        let idx = self.state.presets.iter().position(|p| p.id == cur.id).unwrap_or(0);
        let next = if idx + 1 < self.state.presets.len() {
            self.state.presets[idx + 1].id.clone()
        } else {
            self.state.presets[idx.saturating_sub(1)].id.clone()
        };
        let name = cur.name.clone();
        self.edit(cx, |s| {
            s.presets.retain(|p| p.id != cur.id);
            s.sequences.retain(|q| q.id != cur.sequence_id);
            s.ui.selected_preset_id = next;
        });
        self.editing = None;
        self.open_picker = None;
        self.toast(cx, format!("{name} deleted."));
    }

    pub fn editor_sequence_id(&self) -> Option<String> {
        if let Some(id) = &self.edit_sequence_id {
            if self.state.sequences.iter().any(|q| q.id == *id) {
                return Some(id.clone());
            }
        }
        self.selected_preset().map(|p| p.sequence_id.clone())
    }

    pub fn bindings_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.edit_sequence_id = None;
        let Some(preset) = self.selected_preset().cloned() else {
            return div().child(muted("No presets. Press New to add one.")).into_any_element();
        };
        let host = self.shared.host.clone();
        let host_enabled = host.enabled;
        let presets = self.state.presets.clone();
        let seq = self
            .state
            .sequences
            .iter()
            .find(|s| s.id == preset.sequence_id)
            .cloned();
        let action_count = seq
            .as_ref()
            .map(|s| s.actions.iter().filter(|a| !a.is_delay()).count())
            .unwrap_or(0);
        let selected_count = presets.iter().filter(|p| p.enabled && p.include_in_playback).count();
        let last_output = host.output.first().cloned();
        let helper_ok = self.shared.monitor.helper_connected;
        let helper_text = if helper_ok {
            "Raw Input connected".to_string()
        } else {
            "Raw input not running".to_string()
        };

        // ----- left card: presets and host status -----
        let mut list = div().flex().flex_col().gap(px(4.0));
        for p in &presets {
            let pid = p.id.clone();
            let selected = p.id == preset.id;
            let running = self.host_running(&format!("preset:{}", p.id));
            let enabled = p.enabled;
            let trigger_text = if p.trigger.code.is_empty() { "—".to_string() } else { describe_trigger(&p.trigger) };
            let check = div()
                .id(SharedString::from(format!("check-{}", p.id)))
                .size(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .rounded(px(7.0))
                .border_1()
                .border_color(if enabled { c(ACCENT) } else { c(0x3a3b42) })
                .bg(if enabled { c(ACCENT) } else { clear() })
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .text_color(c(ACCENT_INK))
                .cursor_pointer()
                .when(enabled, |d| d.child("✓"))
                .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let pid = pid.clone();
                    this.update_preset(&pid, cx, |p| p.enabled = !p.enabled);
                }));
            let pid2 = p.id.clone();
            let pid3 = p.id.clone();
            let main = div()
                .id(SharedString::from(format!("preset-main-{}", p.id)))
                .flex()
                .flex_1().min_w(px(0.0))
                .items_center()
                .gap(px(7.0))
                .cursor_pointer()
                .overflow_hidden()
                .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.cancel_capture(cx);
                    this.editing = None;
                    this.open_picker = None;
                    let id = pid2.clone();
                    this.edit(cx, move |s| s.ui.selected_preset_id = id);
                }))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(!enabled, |d| d.text_color(c(DIM)))
                        .truncate()
                        .child(p.name.clone()),
                )
                .when(running, |d| d.child(dot(GOOD, 6.0)));
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .px(px(9.0))
                    .py(px(7.0))
                    .rounded(px(11.0))
                    .border_1()
                    .when(selected, |d| d.bg(c(0x23242b)).border_color(c(0x36373f)))
                    .when(!selected, |d| d.border_color(clear()))
                    .child(check)
                    .child(main)
                    .child(
                        div()
                            .id(SharedString::from(format!("preset-trig-{}", p.id)))
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(999.0))
                            .border_1()
                            .border_color(c(BORDER))
                            .bg(c(INSET))
                            .cursor_pointer()
                            .hover(|s| s.border_color(c(ACCENT)))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if self.capturing && selected { c(WARN) } else { c(MUTED) })
                            .whitespace_nowrap()
                            .child(if self.capturing && selected { "Press a key…".to_string() } else { trigger_text })
                            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                let id = pid3.clone();
                                this.cancel_capture(cx);
                                this.editing = None;
                                this.open_picker = None;
                                this.edit(cx, move |s| s.ui.selected_preset_id = id);
                                this.start_trigger_capture(cx);
                            })),
                    ),
            );
        }

        let start_selected = btn_primary("start-selected", "Start selected macros")
            .w_full()
            .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let n = this.state.presets.iter().filter(|p| p.enabled && p.include_in_playback).count();
                this.runtime.send(crate::runtime::Command::StartSelected);
                if n > 0 {
                    this.toast(cx, format!("Started {n} preset{}.", if n == 1 { "" } else { "s" }));
                } else {
                    this.toast(cx, "Nothing started. See the message below.");
                }
            }));
        let enable_btn = if host_enabled {
            btn_ghost("toggle-macros", "Disable macros")
        } else {
            btn_primary("toggle-macros", "Enable macros")
        }
        .w_full()
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            this.set_macros_enabled(cx, !host_enabled);
        }));

        let running_line: AnyElement = if host.running.is_empty() {
            div().into_any_element()
        } else {
            let names: Vec<String> = host.running.iter().map(|r| r.label.clone()).collect();
            div()
                .flex()
                .items_center()
                .gap(px(7.0))
                .text_size(px(11.5))
                .text_color(c(MUTED))
                .child(dot(GOOD, 6.0))
                .child(format!("Running: {}", names.join(", ")))
                .into_any_element()
        };
        let message_box: AnyElement = if host.message.is_empty() {
            div().into_any_element()
        } else {
            div()
                .p(px(10.0))
                .rounded(px(10.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .text_size(px(11.5))
                .text_color(c(MUTED))
                .line_height(px(16.0))
                .child(host.message.clone())
                .into_any_element()
        };

        // Toggle key chips: one key (other than F10) turns macros on and off.
        let toggle_now = self.state.toggle_hotkey.clone();
        let mut toggle_row = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0));
        toggle_row = toggle_row.child(
            btn_small("toggle-key-off", "Off", !toggle_now.is_empty()).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.edit(cx, |s| s.toggle_hotkey.clear());
                this.toast(cx, "Toggle key is off. F10 still stops all macros.");
            })),
        );
        for key in TOGGLE_KEY_CHOICES {
            let active = toggle_now == *key;
            let key_owned = key.to_string();
            toggle_row = toggle_row.child(
                btn_small(format!("toggle-key-{key}"), *key, !active).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let key_owned = key_owned.clone();
                    this.edit(cx, |s| s.toggle_hotkey = key_owned.clone());
                    this.toast(cx, format!("{key_owned} turns macros on and off. F10 still stops all macros."));
                })),
            );
        }
        let toggle_line = if toggle_now.is_empty() {
            "Toggle key: off · F10 stops all macros".to_string()
        } else {
            format!("{toggle_now} turns macros on and off · F10 stops all macros")
        };

        // Macro recorder: keys and mouse buttons become a new editable sequence.
        let recording = self.shared.recording;
        let rec_steps = self.shared.record_steps;
        let rec_btn = if recording {
            btn_primary("record-macro", "Stop recording")
        } else {
            btn_ghost("record-macro", "Record macro")
        }
        .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            if this.shared.recording {
                this.runtime.send(crate::runtime::Command::StopRecording);
                this.toast(cx, "Recording stopped. The steps go into a new macro.");
            } else {
                this.runtime.send(crate::runtime::Command::StartRecording);
                this.toast(cx, "Recording… press keys or mouse buttons. Press F10, Esc or Stop to finish. 6 s max.");
                cx.notify();
            }
        }));
        let rec_note = if recording {
            format!("Recording… {rec_steps} steps. Press F10, Esc or Stop recording to finish.")
        } else {
            "Records keys and mouse buttons with the real gaps between them. No random delays. The result is a new editable sequence.".to_string()
        };

        let left = card()
            .w(px(336.0))
            .flex_shrink_0()
            .gap(px(0.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(
                                div()
                                    .size(px(26.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(9.0))
                                    .bg(c(0x1e1f24))
                                    .border_1()
                                    .border_color(c(BORDER))
                                    .text_size(px(10.0))
                                    .text_color(c(ACCENT))
                                    .child("▶"),
                            )
                            .child(h2("Fortnite")),
                    )
                    .child(
                        btn_small("add-preset", "+ New", true)
                            .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| this.add_preset(cx))),
                    ),
            )
            .child(section("Presets", Some(format!("{} presets", presets.len()))))
            .child(div().flex().flex_col().gap(px(4.0)).child(list))
            .child(div().mt(px(12.0)).child(start_selected))
            .child(
                div().mt(px(7.0)).child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(DIM))
                        .child(format!("{selected_count} of {} presets are enabled and included in playback.", presets.len())),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .mt(px(14.0))
                    .pt(px(14.0))
                    .border_t_1()
                    .border_color(c(BORDER_SOFT))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(dot(if host_enabled { GOOD } else { DIM }, 7.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(if host_enabled { "Macros enabled" } else { "Macros disabled" }),
                            ),
                    )
                    .child(div().text_size(px(11.5)).text_color(c(DIM)).child(toggle_line))
                    .child(enable_btn)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(label("TOGGLE MACROS KEY"))
                            .child(toggle_row),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(label("MACRO RECORDER"))
                            .child(rec_btn)
                            .child(div().text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(rec_note)),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c(DIM))
                            .line_height(px(16.0))
                            .child("In game: keep the game window in front. Windows blocks macro input from a normal app to an administrator game, so start Noraway as administrator too in that case."),
                    )
                    .child(running_line)
                    .child(message_box),
            );

        // ----- right card: editor -----
        let name_field = self.field(cx, Field::PresetName, FieldStyle::Title, "Preset name");
        let include_toggle = toggle(
            "include-toggle",
            "Include in playback",
            None,
            preset.include_in_playback,
        )
        .flex_shrink_0()
        .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let pid = this.state.ui.selected_preset_id.clone();
            this.update_preset(&pid, cx, |p| p.include_in_playback = !p.include_in_playback);
        }));
        let delete_btn = btn_small("delete-preset", "Delete", true)
            .text_color(c(DANGER))
            .border_color(ca(DANGER, 0.35))
            .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| this.delete_preset(cx)));

        let editor_head = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(name_field)
            .child(include_toggle)
            .child(delete_btn);

        // Game buttons
        let tab = self.state.ui.bind_tab;
        let mut layout_seg = seg_group();
        for t in BindTab::ALL {
            let active = tab == t;
            layout_seg = layout_seg.child(seg_item(format!("bindtab-{}", t.label()), t.label(), active).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.editing = None;
                    this.edit(cx, |s| s.ui.bind_tab = t);
                }),
            ));
        }
        let game_buttons: AnyElement = if tab == BindTab::All {
            let mut table = div().flex().flex_col().gap(px(5.0)).mt(px(9.0));
            let head = div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().w(px(104.0)).child(label("LAYOUT")))
                .children(GameSlotId::ALL.iter().map(|slot| div().flex_1().child(label(slot.label()))));
            table = table.child(head);
            for layout in noraway_core::types::LayoutId::ALL {
                let slots = preset.game_buttons.for_layout(layout);
                table = table.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .py(px(3.0))
                        .child(div().w(px(104.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(layout.label()))
                        .children(GameSlotId::ALL.iter().map(|slot| {
                            let v = slots.get(*slot);
                            div()
                                .flex_1().min_w(px(0.0))
                                .text_size(px(12.0))
                                .text_color(if v.is_empty() { c(DIM) } else { c(TEXT) })
                                .child(if v.is_empty() { "—".to_string() } else { v.to_string() })
                        })),
                );
            }
            table.into_any_element()
        } else if let Some(layout) = tab.layout() {
            let mut fields = div().flex().flex_row().gap(px(10.0)).mt(px(9.0));
            for slot in GameSlotId::ALL {
                let f = self.field(cx, Field::Slot(slot), FieldStyle::Input, "—");
                fields = fields.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .flex_1().min_w(px(0.0))
                        .child(label(slot.label()))
                        .child(f),
                );
            }
            let _ = layout;
            fields.into_any_element()
        } else {
            div().into_any_element()
        };

        // Trigger
        let capturing = self.capturing;
        let trigger_text = if capturing {
            "Press any key or mouse button now… (Esc cancels)".to_string()
        } else if preset.trigger.code.is_empty() {
            "Not set — click here and press a key".to_string()
        } else {
            format!("{} (click to change)", describe_trigger(&preset.trigger))
        };
        let trigger_field = div()
            .id("trigger-field")
            .flex()
            .flex_col()
            .gap(px(3.0))
            .flex_1().min_w(px(0.0))
            .px(px(13.0))
            .py(px(9.0))
            .rounded(px(12.0))
            .bg(c(INSET))
            .border_1()
            .border_color(if capturing { c(ACCENT) } else { c(BORDER) })
            .cursor_pointer()
            .hover(|s| s.border_color(c(0x4a4b55)))
            .child(label("TRIGGER — KEY OR MOUSE BUTTON"))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(capturing, |d| d.text_color(c(WARN)))
                    .when(!capturing && preset.trigger.code.is_empty(), |d| d.text_color(c(ACCENT)))
                    .child(trigger_text),
            )
            .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                if this.capturing {
                    this.cancel_capture(cx);
                } else {
                    this.start_trigger_capture(cx);
                }
            }));
        let mut playback_seg = seg_group();
        for mode in PlaybackMode::ALL {
            let active = preset.playback == mode;
            playback_seg = playback_seg.child(
                seg_item(format!("playback-{}", mode.label()), mode.label(), active).on_click(
                    cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let pid = this.state.ui.selected_preset_id.clone();
                        this.update_preset(&pid, cx, |p| {
                            p.playback = mode;
                            // Hold until release only works as a Hold preset.
                            if mode != PlaybackMode::Hold {
                                p.hold_until_release = false;
                            }
                        });
                    }),
                ),
            );
        }
        let trigger_row = div()
            .flex()
            .flex_row()
            .items_end()
            .gap(px(12.0))
            .child(trigger_field)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(label("PLAYBACK"))
                    .child(playback_seg),
            );
        let trigger_help = div()
            .mt(px(6.0))
            .text_size(px(11.5))
            .text_color(c(DIM))
            .line_height(px(17.0))
            .child("To bind a macro: click TRIGGER (or the key chip in the Presets list), then press the key or mouse button you want. Esc cancels. The binding saves by itself.");

        let hold_slider = self.slider(cx, SliderId::Hold, "Button hold");
        let repeat_slider = self.slider(cx, SliderId::Repeat, "Repeat gap");
        let run_slider = self.slider(cx, SliderId::RunCount, "Run count");
        let sliders_row = div()
            .flex()
            .flex_row()
            .gap(px(12.0))
            .mt(px(14.0))
            .child(boxed().flex_1().min_w(px(0.0)).child(hold_slider))
            .child(boxed().flex_1().min_w(px(0.0)).child(repeat_slider))
            .child(boxed().flex_1().min_w(px(0.0)).child(run_slider));

        let confirm_toggle: AnyElement = if preset.hold_until_release {
            // Not used while the preset holds keys: the trigger release stops
            // the preset and sends the key releases.
            div().into_any_element()
        } else {
            toggle(
                "confirm-toggle",
                "Confirm on release",
                Some("Wait for the trigger release before the preset runs.".into()),
                preset.confirm_on_release,
            )
            .mt(px(14.0))
            .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let pid = this.state.ui.selected_preset_id.clone();
                this.update_preset(&pid, cx, |p| p.confirm_on_release = !p.confirm_on_release);
            }))
            .into_any_element()
        };
        let hold_toggle = toggle(
            "hold-toggle",
            "Hold until release — hold the button to drag",
            Some("Press and hold the trigger: keys stay down while you hold. Let go to stop.".into()),
            preset.hold_until_release,
        )
        .mt(px(14.0))
        .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let pid = this.state.ui.selected_preset_id.clone();
            this.update_preset(&pid, cx, |p| {
                p.hold_until_release = !p.hold_until_release;
                if p.hold_until_release {
                    p.playback = PlaybackMode::Hold;
                    p.confirm_on_release = false;
                }
            });
        }));
        let playback_hint = if preset.hold_until_release {
            "Hold: hold the trigger to drag. The keys stay down while you hold. Let go to stop.".to_string()
        } else if preset.playback == PlaybackMode::Tap && preset.repeat_count > 1 {
            format!(
                "Tap: runs {} times per trigger press, {} ms between runs. Run count 1 = once.",
                preset.repeat_count, preset.repeat_gap_ms
            )
        } else {
            preset.playback.hint().to_string()
        };

        let pid_test = preset.id.clone();
        let test_btn = btn_ghost("test-preset", "Test preset").on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            this.start_preset(&pid_test, cx);
        }));
        let seq_btn = btn_ghost("edit-sequence", "Edit sequence").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            this.seq_open = !this.seq_open;
            this.open_picker = None;
            cx.notify();
        }));
        let pid_start = preset.id.clone();
        let start_btn = btn_primary("start-preset", format!("▶ Start {} - {}", preset.button_hold_ms, preset.name)).on_click(
            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.start_preset(&pid_start, cx);
            }),
        );
        let actions_row = div()
            .flex()
            .items_center()
            .gap(px(9.0))
            .mt(px(16.0))
            .child(test_btn)
            .child(seq_btn)
            .child(div().flex_1().flex().justify_end().child(start_btn));

        // Output strip
        let output_text = match &last_output {
            Some(o) => o.text.clone(),
            None => "Nothing sent yet. Press Test preset.".to_string(),
        };
        let output_strip = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(14.0))
            .p(px(12.0))
            .mt(px(16.0))
            .rounded(px(12.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .flex_1().min_w(px(0.0))
                    .overflow_hidden()
                    .child(label("LAST OUTPUT"))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c(TEXT))
                            .truncate()
                            .child(output_text),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(5.0))
                    .flex_shrink_0()
                    .child(div().text_size(px(11.5)).text_color(c(MUTED)).child(format!("{} runs · {} actions", host.runs, host.actions)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if helper_ok { c(GOOD) } else { c(DIM) })
                            .child(dot(if helper_ok { GOOD } else { DIM }, 6.0))
                            .child(helper_text),
                    ),
            );

        let sequence_panel: AnyElement = if self.seq_open {
            if let Some(sequence) = &seq {
                let delays = sequence.actions.len().saturating_sub(action_count);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .mt(px(18.0))
                    .pt(px(16.0))
                    .border_t_1()
                    .border_color(c(BORDER_SOFT))
                    .child(section(
                        &format!("Sequence — {}", preset.name),
                        Some(format!("{action_count} actions · {delays} delays")),
                    ))
                    .child(self.sequence_editor(cx))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(DIM))
                            .line_height(px(17.0))
                            .child("Pad actions are sent as the keyboard key next to them, because the input API cannot press controller buttons. Changes save as you type."),
                    )
                    .into_any_element()
            } else {
                div().into_any_element()
            }
        } else {
            div().into_any_element()
        };

        let editor = card().flex_1().min_w(px(0.0)).child(editor_head).child(section("Game buttons — what Noraway sends", Some(format!("{} layout", tab.label())))).child(layout_seg).child(game_buttons).child(divider()).child(section("Trigger — what you press to run this macro", None)).child(trigger_row).child(trigger_help).child(
            div()
                .mt(px(8.0))
                .text_size(px(11.5))
                .text_color(c(DIM))
                .line_height(px(17.0))
                .child(playback_hint),
        ).child(sliders_row).child(confirm_toggle).child(hold_toggle).child(actions_row).child(output_strip).child(sequence_panel);

        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .child(div().flex().flex_col().gap(px(0.0)).child(left))
            .child(editor)
            .into_any_element()
    }

    fn start_preset(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.shared.host.enabled {
            self.toast(cx, "Macros are disabled. Turn on Enable macros first.");
            return;
        }
        self.runtime.send(crate::runtime::Command::TestPreset(id.to_string()));
    }
}
