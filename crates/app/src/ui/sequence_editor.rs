//! Sequence editor: the ordered list of actions of the selected preset.
//! Every value is changed through inline trays, so no popup window is needed.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::{mouse_button_label, pad_label};
use noraway_core::keymap::MACRO_KEY_CHOICES;
use noraway_core::presets::{create_delay_action, create_key_action, create_mouse_action, create_move_action, create_pad_action};
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::{NorawayApp, Picker, SliderId, hash_id};

fn is_wheel(button: MacroMouseButton) -> bool {
    matches!(button, MacroMouseButton::WheelUp | MacroMouseButton::WheelDown)
}

impl NorawayApp {
    pub fn find_action(&self, id: &str) -> Option<&MacroAction> {
        let seq_id = self.editor_sequence_id()?;
        let seq = self.state.sequences.iter().find(|q| q.id == seq_id)?;
        seq.actions.iter().find(|a| a.id() == id)
    }

    pub fn action_id_by_hash(&self, hash: u64) -> Option<String> {
        let seq_id = self.editor_sequence_id()?;
        let seq = self.state.sequences.iter().find(|q| q.id == seq_id)?;
        seq.actions.iter().find(|a| hash_id(a.id()) == hash).map(|a| a.id().to_string())
    }

    pub fn edit_sequence_action(&mut self, action_id: &str, cx: &mut Context<Self>, f: impl FnOnce(&mut MacroAction)) {
        let Some(seq_id) = self.editor_sequence_id() else {
            return;
        };
        let aid = action_id.to_string();
        self.edit(cx, |s| {
            if let Some(seq) = s.sequences.iter_mut().find(|q| q.id == seq_id) {
                if let Some(a) = seq.actions.iter_mut().find(|a| a.id() == aid) {
                    f(a);
                }
            }
        });
    }

    fn change_actions(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Vec<MacroAction>)) {
        let Some(seq_id) = self.editor_sequence_id() else {
            return;
        };
        self.edit(cx, |s| {
            if let Some(seq) = s.sequences.iter_mut().find(|q| q.id == seq_id) {
                f(&mut seq.actions);
            }
        });
    }

    fn add_action(&mut self, kind: u8, cx: &mut Context<Self>) {
        let action = match kind {
            0 => create_key_action("A", true),
            1 => create_mouse_action(MacroMouseButton::Left, true),
            2 => create_move_action(5, 0),
            3 => create_pad_action(PadButton::A, "F", true),
            _ => create_delay_action(50),
        };
        self.change_actions(cx, |actions| actions.push(action));
    }

    fn picker_button(&self, id: String, text: String, open: bool) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(9.0))
            .bg(c(INSET))
            .border_1()
            .border_color(if open { c(ACCENT) } else { c(BORDER) })
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|s| s.border_color(c(0x4a4b55)))
            .child(text)
            .child(div().text_size(px(9.0)).text_color(c(DIM)).child("▾"))
    }

    fn state_seg(&self, cx: &mut Context<Self>, action_id: &str, down: bool, kind: u8) -> Div {
        let id = action_id.to_string();
        let id2 = action_id.to_string();
        div().flex().items_center().gap(px(2.0)).p(px(2.0)).rounded(px(999.0)).bg(c(INSET)).border_1().border_color(c(BORDER_SOFT))
            .child(
                seg_item(format!("{kind}-down-{action_id}"), "Down", down).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let id = id.clone();
                    this.edit_sequence_action(&id, cx, |a| match a {
                        MacroAction::Key { down, .. } | MacroAction::Mouse { down, .. } | MacroAction::Pad { down, .. } => *down = true,
                        _ => {}
                    });
                })),
            )
            .child(
                seg_item(format!("{kind}-up-{action_id}"), "Up", !down).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let id = id2.clone();
                    this.edit_sequence_action(&id, cx, |a| match a {
                        MacroAction::Key { down, .. } | MacroAction::Mouse { down, .. } | MacroAction::Pad { down, .. } => *down = false,
                        _ => {}
                    });
                })),
            )
    }

    fn key_tray(&mut self, cx: &mut Context<Self>, action_id: String) -> Div {
        let mut tray = div().flex().flex_row().flex_wrap().gap(px(5.0)).p(px(10.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER));
        for key in MACRO_KEY_CHOICES {
            let aid = action_id.clone();
            let k = *key;
            tray = tray.child(btn_small(format!("pick-{aid}-{k}"), k, true).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let aid = aid.clone();
                this.open_picker = None;
                this.edit_sequence_action(&aid, cx, |a| match a {
                    MacroAction::Key { key, .. } | MacroAction::Pad { key, .. } => *key = k.to_string(),
                    _ => {}
                });
            })));
        }
        tray
    }

    pub fn sequence_editor(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(seq_id) = self.editor_sequence_id() else {
            return div().into_any_element();
        };
        let Some(seq) = self.state.sequences.iter().find(|q| q.id == seq_id).cloned() else {
            return div().into_any_element();
        };
        let open = self.open_picker.clone();
        let mut col = div().flex().flex_col().gap(px(7.0));

        if seq.actions.is_empty() {
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .py(px(24.0))
                    .px(px(18.0))
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .bg(c(INSET))
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Add your first action"))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(DIM))
                            .line_height(px(17.0))
                            .child("Key press, mouse button, mouse move, pad button or a delay in milliseconds. Actions run from top to bottom."),
                    ),
            );
        }

        let count = seq.actions.len();
        for (index, a) in seq.actions.iter().enumerate() {
            let aid = a.id().to_string();
            let index_text = format!("{:02}", index + 1);
            let mut fields = div().flex().flex_row().flex_wrap().items_center().gap(px(8.0)).flex_1();

            // ---- action fields ----
            match a {
                MacroAction::Key { key, down, .. } => {
                    let tag = row_tag("Key", GOOD);
                    let open_key = open == Some(Picker::ActionKey(aid.clone()));
                    let key_label = if key.is_empty() { "No key".to_string() } else { key.clone() };
                    let pid = aid.clone();
                    let btn = self.picker_button(format!("act-key-{aid}"), key_label, open_key).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let p = Picker::ActionKey(pid.clone());
                        this.open_picker = if this.open_picker == Some(p.clone()) { None } else { Some(p) };
                        cx.notify();
                    }));
                    let seg = self.state_seg(cx, &aid, *down, 0);
                    fields = fields.child(tag).child(btn).child(seg);
                }
                MacroAction::Mouse { button, down, .. } => {
                    let tag = row_tag("Mouse", WARN);
                    let open_btn = open == Some(Picker::ActionMouse(aid.clone()));
                    let pid = aid.clone();
                    let btn = self.picker_button(format!("act-mouse-{aid}"), mouse_button_label(*button).to_string(), open_btn).on_click(
                        cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let p = Picker::ActionMouse(pid.clone());
                            this.open_picker = if this.open_picker == Some(p.clone()) { None } else { Some(p) };
                            cx.notify();
                        }),
                    );
                    fields = fields.child(tag).child(btn);
                    if is_wheel(*button) {
                        fields = fields.child(div().text_size(px(11.5)).text_color(c(DIM)).child("wheel step"));
                    } else {
                        let seg = self.state_seg(cx, &aid, *down, 1);
                        fields = fields.child(seg);
                    }
                }
                MacroAction::Move { dx, dy, .. } => {
                    let tag = row_tag("Move", 0x8ab4f8);
                    let xv = step_number(cx, format!("move-x-{aid}"), *dx, aid.clone(), 0);
                    let yv = step_number(cx, format!("move-y-{aid}"), *dy, aid.clone(), 1);
                    fields = fields
                        .child(tag)
                        .child(xv)
                        .child(div().text_size(px(11.5)).text_color(c(DIM)).child("×"))
                        .child(yv)
                        .child(div().text_size(px(11.5)).text_color(c(DIM)).child("px"));
                }
                MacroAction::Pad { button, key, down, .. } => {
                    let tag = row_tag("Pad", 0xc59bf0);
                    let open_btn = open == Some(Picker::ActionPadButton(aid.clone()));
                    let pid = aid.clone();
                    let btn = self.picker_button(format!("act-pad-{aid}"), pad_label(*button).to_string(), open_btn).on_click(
                        cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let p = Picker::ActionPadButton(pid.clone());
                            this.open_picker = if this.open_picker == Some(p.clone()) { None } else { Some(p) };
                            cx.notify();
                        }),
                    );
                    let open_key = open == Some(Picker::ActionPadKey(aid.clone()));
                    let pid2 = aid.clone();
                    let klabel = if key.is_empty() { "No key".to_string() } else { key.clone() };
                    let kbtn = self.picker_button(format!("act-padkey-{aid}"), klabel, open_key).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let p = Picker::ActionPadKey(pid2.clone());
                        this.open_picker = if this.open_picker == Some(p.clone()) { None } else { Some(p) };
                        cx.notify();
                    }));
                    let seg = self.state_seg(cx, &aid, *down, 2);
                    fields = fields
                        .child(tag)
                        .child(btn)
                        .child(div().text_size(px(11.5)).text_color(c(DIM)).child("→"))
                        .child(kbtn)
                        .child(seg);
                }
                MacroAction::Delay { .. } => {
                    let tag = row_tag("Delay", MUTED);
                    let slider = self.slider(cx, SliderId::Delay(hash_id(&aid)), "Delay");
                    fields = fields.child(tag).child(div().w(px(250.0)).child(slider));
                }
            }
            let _ = &mut fields;

            // ---- tools ----
            let aid_up = aid.clone();
            let aid_down = aid.clone();
            let aid_del = aid.clone();
            let tools = div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    btn_small(format!("up-{aid}"), "↑", true)
                        .when(index == 0, |d| d.opacity(0.35))
                        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let id = aid_up.clone();
                            let idx = index;
                            if idx == 0 {
                                return;
                            }
                            this.change_actions(cx, |actions| actions.swap(idx - 1, idx));
                        })),
                )
                .child(
                    btn_small(format!("down-{aid}"), "↓", true)
                        .when(index + 1 == count, |d| d.opacity(0.35))
                        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let idx = index;
                            if idx + 1 >= count {
                                return;
                            }
                            this.change_actions(cx, |actions| actions.swap(idx, idx + 1));
                        })),
                )
                .child(
                    btn_small(format!("del-{aid}"), "✕", true)
                        .text_color(c(DANGER))
                        .border_color(ca(DANGER, 0.3))
                        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let id = aid_del.clone();
                            this.open_picker = None;
                            this.change_actions(cx, |actions| actions.retain(|a| a.id() != id));
                        })),
                );

            let row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .p(px(9.0))
                .rounded(px(12.0))
                .bg(c(CARD_2))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .child(div().w(px(20.0)).text_size(px(10.5)).font_weight(FontWeight::BOLD).text_color(c(DIM)).child(index_text))
                .child(fields)
                .child(tools);

            // ---- trays ----
            let tray: AnyElement = match &open {
                Some(Picker::ActionKey(id)) if *id == aid => self.key_tray(cx, aid.clone()).into_any_element(),
                Some(Picker::ActionPadKey(id)) if *id == aid => self.key_tray(cx, aid.clone()).into_any_element(),
                Some(Picker::ActionMouse(id)) if *id == aid => {
                    let mut tray = div().flex().flex_wrap().gap(px(5.0)).p(px(10.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER));
                    for b in MacroMouseButton::ALL {
                        let aid2 = aid.clone();
                        let active = matches!(a, MacroAction::Mouse { button, .. } if *button == b);
                        tray = tray.child(btn_small(format!("pick-mouse-{aid}-{:?}", b), mouse_button_label(b), !active).on_click(
                            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                let aid2 = aid2.clone();
                                this.open_picker = None;
                                this.edit_sequence_action(&aid2, cx, |a| {
                                    if let MacroAction::Mouse { button, down, .. } = a {
                                        *button = b;
                                        if is_wheel(b) {
                                            *down = true;
                                        }
                                    }
                                });
                            }),
                        ));
                    }
                    tray.into_any_element()
                }
                Some(Picker::ActionPadButton(id)) if *id == aid => {
                    let mut tray = div().flex().flex_wrap().gap(px(5.0)).p(px(10.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER));
                    for b in PadButton::ALL {
                        let aid2 = aid.clone();
                        let active = matches!(a, MacroAction::Pad { button, .. } if *button == b);
                        tray = tray.child(btn_small(format!("pick-pad-{aid}-{}", b.key()), pad_label(b), !active).on_click(
                            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                let aid2 = aid2.clone();
                                this.open_picker = None;
                                this.edit_sequence_action(&aid2, cx, |a| {
                                    if let MacroAction::Pad { button, key, .. } = a {
                                        *button = b;
                                        if key.is_empty() {
                                            *key = noraway_core::format::pad_default_key(b).to_string();
                                        }
                                    }
                                });
                            }),
                        ));
                    }
                    tray.into_any_element()
                }
                _ => div().into_any_element(),
            };

            col = col.child(div().flex().flex_col().gap(px(6.0)).child(row).child(tray));
        }

        // ---- add buttons ----
        let adds = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(7.0))
            .mt(px(4.0))
            .child(btn_small("add-key", "+ Key", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| this.add_action(0, cx))))
            .child(btn_small("add-mouse", "+ Mouse", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| this.add_action(1, cx))))
            .child(btn_small("add-move", "+ Move", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| this.add_action(2, cx))))
            .child(btn_small("add-pad", "+ Pad", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| this.add_action(3, cx))))
            .child(btn_small("add-delay", "+ Delay", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| this.add_action(4, cx))));
        col = col.child(adds);
        col.into_any_element()
    }
}

fn row_tag(text: &'static str, color: u32) -> Div {
    div()
        .w(px(46.0))
        .flex_shrink_0()
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(c(color))
        .child(text)
}

/// A small number stepper (value with − and + buttons) for Move dx / dy.
fn step_number(cx: &mut Context<NorawayApp>, id: String, value: i32, action_id: String, which: u8) -> Div {
    let minus = format!("{id}-minus");
    let plus = format!("{id}-plus");
    let a1 = action_id.clone();
    let a2 = action_id;
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            btn_small(minus, "−", true).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let id = a1.clone();
                this.edit_sequence_action(&id, cx, |a| {
                    if let MacroAction::Move { dx, dy, .. } = a {
                        if which == 0 { *dx -= 1; } else { *dy -= 1; }
                    }
                });
            })),
        )
        .child(
            div()
                .id(format!("{id}-val"))
                .min_w(px(44.0))
                .flex()
                .items_center()
                .justify_center()
                .py(px(5.0))
                .px(px(8.0))
                .rounded(px(9.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER))
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{value}")),
        )
        .child(
            btn_small(plus, "+", true).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let id = a2.clone();
                this.edit_sequence_action(&id, cx, |a| {
                    if let MacroAction::Move { dx, dy, .. } = a {
                        if which == 0 { *dx += 1; } else { *dy += 1; }
                    }
                });
            })),
        )
}
