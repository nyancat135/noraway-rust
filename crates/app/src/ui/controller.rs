//! Controller screen: Xbox / PlayStation / Switch pictures with clickable
//! buttons, the selected button chip and the controller health card.

use gpui::prelude::*;
use gpui::*;
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::{pads, NorawayApp};

impl NorawayApp {
    fn hotspot(&self, cx: &mut Context<Self>, layout: PadTab, b: PadButton, selected: PadButton) -> Stateful<Div> {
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
        let layout: PadTab = match tab {
            PadTab::Playstation => PadTab::Playstation,
            PadTab::Switch => PadTab::Switch,
            _ => PadTab::Xbox,
        };
        let selected = self.state.ui.controller_button;
        let sel_label = pads::btn_label(layout, selected);
        let gamepads = self.shared.gamepads.clone();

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
        for t in PadTab::ALL {
            tabs_seg = tabs_seg.child(seg_item(format!("pad-tab-{}", t.label()), t.label(), tab == t).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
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
                        .child("Click a button on the controller to see its name in each layout. Picture: original Noraway artwork, generated for this app (own work, free to use)."),
                ),
        );

        let left_more: AnyElement = if tab == PadTab::All {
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
                        .child(div().w(px(84.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(pads::btn_label(PadTab::Xbox, b)))
                        .child(div().w(px(110.0)).text_size(px(12.0)).child(pads::btn_label(PadTab::Playstation, b)))
                        .child(div().w(px(110.0)).text_size(px(12.0)).child(pads::btn_label(PadTab::Switch, b)))
                        .child(div().flex_1().min_w(px(0.0)).text_size(px(12.0)).text_color(c(MUTED)).child(pads::name(PadTab::Xbox, b))),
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
        let selected_chip = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(label("SELECTED BUTTON"))
            .child(chip(format!(
                "{} · {}",
                if tab == PadTab::All { "Xbox" } else { pads::layout_title(tab) },
                sel_label
            )));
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
                .child("Playing through XInput. Live sticks, triggers, buttons and battery are in Controller health below.")
                .into_any_element()
        };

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
                    .child(selected_chip)
                    .child(connection)
                    .child(connection_hint),
            )
            .child(left_more);

        let health = self.pad_health_card(&gamepads);
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w_full()
            .min_w(px(0.0))
            .child(left_card)
            .child(health)
            .into_any_element()
    }

    /// Controller health card: live sticks, triggers, held buttons and battery.
    fn pad_health_card(&self, gamepads: &crate::runtime::GamepadsState) -> AnyElement {
        use noraway_core::pad_health::{stick_percent, trigger_percent};
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .child(h2("Controller health"))
            .child(badge(
                if gamepads.pad.is_some() { "LIVE" } else { "NO CONTROLLER" },
                if gamepads.pad.is_some() { GOOD } else { DIM },
            ));
        let Some(pad) = gamepads.pad.as_ref() else {
            let text = if cfg!(windows) {
                "Connect an Xbox-compatible controller by USB or Bluetooth and press a button. Live sticks, triggers, buttons and battery come from XInput on Windows."
            } else {
                "Live sticks, triggers, buttons and battery are read through XInput on Windows. On Linux the controller buttons work in the tester."
            };
            return card()
                .child(head)
                .child(div().mt(px(10.0)).child(note_box(text, MUTED)))
                .into_any_element();
        };
        let stick = |title: &'static str, x: f32, y: f32| -> AnyElement {
            let x = x.clamp(-1.0, 1.0);
            let y = y.clamp(-1.0, 1.0);
            let edge = x.abs().max(y.abs()) > 0.95;
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .child(label(title))
                .child(
                    div()
                        .relative()
                        .size(px(132.0))
                        .rounded(px(999.0))
                        .bg(c(INSET))
                        .border_1()
                        .border_color(c(BORDER))
                        .child(div().absolute().left(px(65.0)).top(px(8.0)).w(px(1.0)).h(px(114.0)).bg(c(BORDER_SOFT)))
                        .child(div().absolute().top(px(65.0)).left(px(8.0)).h(px(1.0)).w(px(114.0)).bg(c(BORDER_SOFT)))
                        .child(
                            div()
                                .absolute()
                                .left(relative(0.5 + x * 0.40))
                                .top(relative(0.5 + y * 0.40))
                                .ml(px(-7.0))
                                .mt(px(-7.0))
                                .size(px(14.0))
                                .rounded(px(999.0))
                                .bg(if edge { c(WARN) } else { c(ACCENT) }),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("X {:+}% · Y {:+}%", stick_percent(x), stick_percent(y))),
                )
                .into_any_element()
        };
        let trigger_bar = |title: &'static str, v: f32| -> AnyElement {
            let v = v.clamp(0.0, 1.0);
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
                        .child(label(title))
                        .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(format!("{}%", trigger_percent(v)))),
                )
                .child(
                    div()
                        .relative()
                        .h(px(10.0))
                        .w_full()
                        .rounded(px(999.0))
                        .bg(c(INSET))
                        .border_1()
                        .border_color(c(BORDER_SOFT))
                        .child(
                            div()
                                .absolute()
                                .left(px(0.0))
                                .top(px(0.0))
                                .bottom(px(0.0))
                                .w(relative(v))
                                .rounded(px(999.0))
                                .bg(c(ACCENT)),
                        ),
                )
                .into_any_element()
        };
        let buttons: AnyElement = if pad.buttons.is_empty() {
            div().text_size(px(11.5)).text_color(c(DIM)).child("No button is held.").into_any_element()
        } else {
            let mut row = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0));
            for b in &pad.buttons {
                row = row.child(chip(pads::name(PadTab::Xbox, *b)));
            }
            row.into_any_element()
        };
        let battery = if pad.battery.is_empty() {
            "battery not read".to_string()
        } else {
            pad.battery.clone()
        };
        card()
            .child(head)
            .child(div().mt(px(8.0)).text_size(px(11.5)).text_color(c(MUTED)).child(format!("{} · {battery}", pad.name)))
            .child(
                div()
                    .mt(px(12.0))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(22.0))
                    .child(stick("LEFT STICK", pad.left_x, pad.left_y))
                    .child(stick("RIGHT STICK", pad.right_x, pad.right_y))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .flex_1()
                            .min_w(px(220.0))
                            .child(trigger_bar("LEFT TRIGGER (LT)", pad.left_trigger))
                            .child(trigger_bar("RIGHT TRIGGER (RT)", pad.right_trigger)),
                    ),
            )
            .child(div().mt(px(12.0)).flex().flex_col().gap(px(5.0)).child(label("BUTTONS HELD NOW")).child(buttons))
            .child(div().mt(px(10.0)).text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child("Live values of the first connected controller. A dot that does not sit in the middle while you touch nothing can mean stick drift. This test changes no controller setting. Stick Y: up is negative."))
            .into_any_element()
    }
}
