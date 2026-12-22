//! Mouse screen: mouse picture with assignable buttons, devices card and live activity.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::{format_gap, format_int, format_rate};
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::NorawayApp;

const CHIPS: [(&str, &str); 7] = [
    ("WheelUp", "Wheel up"),
    ("LeftClick", "Left click"),
    ("Mouse5", "Mouse 5"),
    ("Mouse4", "Mouse 4"),
    ("RightClick", "Right click"),
    ("MiddleClick", "Middle click"),
    ("WheelDown", "Wheel down"),
];

fn chip_label(trigger: &str) -> &'static str {
    CHIPS.iter().find(|(t, _)| *t == trigger).map(|(_, l)| *l).unwrap_or("Mouse button")
}

impl NorawayApp {
    fn assigned_preset(&self, trigger: &str) -> Option<&Preset> {
        self.state
            .presets
            .iter()
            .find(|p| p.trigger.kind == TriggerKind::Mouse && p.trigger.code == trigger)
    }

    fn assign_chip(&mut self, trigger: &str, preset_id: &str, cx: &mut Context<Self>) {
        let label = chip_label(trigger);
        if preset_id.is_empty() {
            if let Some(cur) = self.assigned_preset(trigger).cloned() {
                let name = cur.name.clone();
                self.update_preset(&cur.id, cx, |p| p.trigger = PresetTrigger::key(""));
                self.toast(cx, format!("{label} cleared from {name}"));
            }
            self.open_chip = None;
            cx.notify();
            return;
        }
        let Some(preset) = self.state.presets.iter().find(|p| p.id == preset_id).cloned() else {
            return;
        };
        let name = preset.name.clone();
        self.open_chip = None;
        self.update_preset(preset_id, cx, |p| p.trigger = PresetTrigger::mouse(trigger));
        self.toast(cx, format!("{name} now starts with {label}"));
    }

    fn mouse_chip(&mut self, trigger: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let label = chip_label(trigger);
        let preset = self.assigned_preset(trigger).cloned();
        let open = self.open_chip.as_deref() == Some(trigger);
        let sub = match &preset {
            Some(p) => format!("→ {}", p.name),
            None => "Assign macro".to_string(),
        };
        let tr = trigger.to_string();
        let button = div()
            .id(format!("mouse-chip-{trigger}"))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(2.0))
            .w(px(178.0))
            .px(px(13.0))
            .py(px(9.0))
            .rounded(px(12.0))
            .bg(if preset.is_some() { ca(GOOD, 0.07) } else { c(CARD_2) })
            .border_1()
            .border_color(if open { c(ACCENT) } else if preset.is_some() { ca(GOOD, 0.4) } else { c(BORDER) })
            .cursor_pointer()
            .hover(|s| s.border_color(c(0x4a4b55)))
            .child(div().text_size(px(12.5)).font_weight(FontWeight::BOLD).child(label))
            .child(
                div()
                    .text_size(px(11.0))
                    .when(preset.is_some(), |d| d.text_color(c(GOOD)))
                    .when(preset.is_none(), |d| d.text_color(c(DIM)))
                    .truncate()
                    .child(sub),
            )
            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let tr = tr.clone();
                this.open_chip = if this.open_chip.as_deref() == Some(tr.as_str()) { None } else { Some(tr) };
                cx.notify();
            }));

        let tray: AnyElement = if open {
            let mut tray = div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .w(px(210.0))
                .p(px(8.0))
                .rounded(px(12.0))
                .bg(c(0x101114))
                .border_1()
                .border_color(c(BORDER))
                .shadow_lg()
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(5.0))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(DIM))
                        .child(format!("Use {label} as trigger for")),
                );
            let presets = self.state.presets.clone();
            for p in presets {
                let here = p.trigger.kind == TriggerKind::Mouse && p.trigger.code == trigger;
                let pid = p.id.clone();
                let tr2 = trigger.to_string();
                tray = tray.child(
                    div()
                        .id(format!("chip-pick-{trigger}-{}", p.id))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .px(px(8.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .when(here, |d| d.bg(c(0x23242b)))
                        .hover(|s| s.bg(c(HOVER)))
                        .child(p.name.clone())
                        .when(here, |d| d.child(div().text_color(c(GOOD)).child("✓")))
                        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let pid = pid.clone();
                            let tr2 = tr2.clone();
                            this.assign_chip(&tr2, &pid, cx);
                        })),
                );
            }
            if let Some(p) = &preset {
                let name = p.name.clone();
                let tr3 = trigger.to_string();
                tray = tray.child(
                    div()
                        .id(format!("chip-clear-{trigger}"))
                        .flex()
                        .items_center()
                        .px(px(8.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .mt(px(3.0))
                        .border_t_1()
                        .border_color(c(BORDER_SOFT))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(DANGER))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(HOVER)))
                        .child(format!("Clear trigger (was {name})"))
                        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let tr3 = tr3.clone();
                            this.assign_chip(&tr3, "", cx);
                        })),
                );
            }
            tray.into_any_element()
        } else {
            div().into_any_element()
        };

        div().flex().flex_col().gap(px(6.0)).child(button).child(tray).into_any_element()
    }

    pub fn mouse_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mouse = self.state.mouse.clone();
        let host_enabled = self.shared.host.enabled;
        let mon = self.shared.monitor.clone();
        let mouse_connected = mon.source.is_raw();
        let assigned_count = CHIPS.iter().filter(|(t, _)| self.assigned_preset(t).is_some()).count();
        let mice: Vec<InputDevice> = mon.devices.iter().filter(|d| d.kind == DeviceKind::Mouse).cloned().collect();
        let detected = mice.iter().find(|d| d.active).or_else(|| mice.first()).cloned();

        // ----- left card -----
        let title_block: AnyElement = if let Some(d) = &detected {
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().text_size(px(11.5)).text_color(c(MUTED)).child("Detected mouse"))
                .child(div().text_size(px(22.0)).font_weight(FontWeight::BOLD).truncate().child(d.name.clone()))
                .into_any_element()
        } else {
            let f = self.field(cx, super::Field::MouseName, super::FieldStyle::Input, "Mouse name");
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .w(px(320.0))
                .child(label("MOUSE NAME"))
                .child(f)
                .into_any_element()
        };
        let helper_chip = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if mouse_connected { c(GOOD) } else { c(DIM) })
            .child(dot(if mouse_connected { GOOD } else { DIM }, 6.0))
            .child(if mouse_connected { "Raw input device" } else { "Raw input not running" });
        let card_head = div().flex().items_center().justify_between().gap(px(12.0)).child(title_block).child(helper_chip);

        let mut left_col = div().flex().flex_col().gap(px(10.0)).items_end().w(px(210.0));
        for t in ["WheelUp", "LeftClick", "Mouse5"] {
            left_col = left_col.child(self.mouse_chip(t, cx));
        }
        let mut right_col = div().flex().flex_col().gap(px(10.0)).items_start().w(px(210.0));
        for t in ["Mouse4", "RightClick", "MiddleClick"] {
            right_col = right_col.child(self.mouse_chip(t, cx));
        }

        let art = div()
            .w(px(120.0))
            .h(px(196.0))
            .relative()
            .flex_shrink_0()
            .rounded(px(60.0))
            .border_1()
            .border_color(c(0x404148))
            .bg(linear_gradient(
                135.0,
                linear_color_stop(c(0x3a3b42), 0.0),
                linear_color_stop(c(0x101114), 1.0),
            ))
            .child(div().absolute().top(px(0.0)).left(px(59.0)).w(px(2.0)).h(px(86.0)).bg(c(0x0c0c0e)))
            .child(
                div()
                    .absolute()
                    .top(px(34.0))
                    .left(px(52.0))
                    .w(px(15.0))
                    .h(px(42.0))
                    .rounded(px(8.0))
                    .bg(c(0x0c0c0e))
                    .border_1()
                    .border_color(c(0x484951))
                    .child(div().absolute().top(px(6.0)).left(px(3.0)).w(px(7.0)).h(px(16.0)).rounded(px(4.0)).bg(c(0x5a5b63))),
            )
            .child(div().absolute().top(px(98.0)).left(px(-3.0)).w(px(7.0)).h(px(20.0)).rounded(px(4.0)).bg(c(0x0c0c0e)).border_1().border_color(c(0x484951)))
            .child(div().absolute().top(px(124.0)).left(px(-3.0)).w(px(7.0)).h(px(20.0)).rounded(px(4.0)).bg(c(0x0c0c0e)).border_1().border_color(c(0x484951)))
            .child(
                div()
                    .absolute()
                    .bottom(px(26.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .text_center()
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(0x5a5b63))
                    .child("Noraway"),
            );

        let stage = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .py(px(18.0))
            .px(px(8.0))
            .mt(px(14.0))
            .rounded(px(16.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .child(left_col)
            .child(art)
            .child(right_col);

        let bottom_chip = div().flex().justify_center().mt(px(4.0)).child(self.mouse_chip("WheelDown", cx));

        let mut mode_seg = seg_group();
        for mode in [MouseMode::Performance, MouseMode::Macros] {
            let active = mouse.mode == mode;
            mode_seg = mode_seg.child(seg_item(format!("mouse-mode-{}", mode.label()), mode.label(), active).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.edit(cx, |s| s.mouse.mode = mode);
                }),
            ));
        }
        let mode_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .mt(px(12.0))
            .child(mode_seg)
            .child(div().text_size(px(11.5)).text_color(c(DIM)).child(format!("{assigned_count} of {} mouse buttons run a macro", CHIPS.len())));

        let mode_note: AnyElement = if mouse.mode == MouseMode::Performance {
            note_box(
                "Device performance is set in your mouse software. Report rate, debounce time and trigger travel live in the mouse firmware (for example Logitech G HUB → Sensitivity → Report Rate). Noraway cannot change them. It measures the rate that really arrives and shows it in Live activity and on Noraway speed.",
                MUTED,
            )
            .into_any_element()
        } else {
            note_box(
                "How mouse macros start: click Assign macro on a button and choose a preset. That preset then starts when you press the mouse button, in the app or in a focused game. F10 stops all macros. Left click, right click and wheel triggers are skipped while Noraway itself is the focused app so normal clicking in the app keeps working.",
                MUTED,
            )
            .into_any_element()
        };

        let toggle_label = if host_enabled { "Disable macros" } else { "Enable macros" };
        let enable_btn = if host_enabled { btn_ghost("mouse-toggle", toggle_label) } else { btn_primary("mouse-toggle", toggle_label) }.on_click(
            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.set_macros_enabled(cx, !host_enabled);
            }),
        );
        let status_row = div()
            .flex()
            .items_center()
            .justify_between()
            .mt(px(12.0))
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
            .child(enable_btn);

        let left_card = card()
            .flex_1().min_w(px(0.0))
            .child(card_head)
            .child(stage)
            .child(bottom_chip)
            .child(mode_row)
            .child(div().mt(px(12.0)).child(mode_note))
            .child(status_row);

        // ----- right column: devices -----
        let mut device_list = div().flex().flex_col().gap(px(5.0)).mt(px(10.0));
        if mon.devices.is_empty() {
            let text = if mon.helper_connected {
                "No mouse or keyboard has been reported yet. Move the mouse or press a key."
            } else {
                "The input monitor is not running, so device names are not available."
            };
            device_list = device_list.child(
                div()
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .text_size(px(12.0))
                    .text_color(c(MUTED))
                    .line_height(px(17.0))
                    .child(text),
            );
        }
        for d in &mon.devices {
            device_list = device_list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(10.0))
                    .bg(if d.active { c(0x22232a) } else { c(INSET) })
                    .border_1()
                    .border_color(if d.active { c(0x3a3b44) } else { c(BORDER_SOFT) })
                    .child(
                        div()
                            .w(px(62.0))
                            .flex_shrink_0()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(c(DIM))
                            .child(d.kind.label()),
                    )
                    .child(div().flex_1().min_w(px(0.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).truncate().child(d.name.clone()))
                    .when(d.active, |el| el.child(badge("ACTIVE", GOOD))),
            );
        }
        let devices_card = card().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(h2("Devices"))
                .child(badge(format!("{} found", mon.devices.len()), MUTED)),
        ).child(device_list).child(
            div()
                .mt(px(8.0))
                .text_size(px(11.5))
                .text_color(c(DIM))
                .line_height(px(17.0))
                .child("Noraway reads the device name from the system (Windows: HID device path and SetupAPI; Linux: the /dev/input device name). The active device is the one that sent the last mouse or keyboard input."),
        );

        // ----- right column: performance -----
        let mut rate_seg = seg_group();
        for hz in REPORT_RATES {
            let active = mouse.requested_rate_hz == hz;
            rate_seg = rate_seg.child(seg_item(format!("rate-{hz}"), format!("{hz} Hz"), active).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.edit(cx, |s| s.mouse.requested_rate_hz = hz);
                }),
            ));
        }
        let apply_btn = btn_small("apply-rate", "Apply rate", false).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let hz = this.state.mouse.requested_rate_hz;
            this.edit(cx, |s| s.mouse.requested_rate_hz = hz);
            this.toast(cx, format!("{hz} Hz saved as requested rate. Noraway cannot change mouse hardware."));
        }));
        let raw_toggle = toggle(
            "raw-button-input",
            "Raw button input",
            Some("Count each raw mouse button report in Live activity and let button triggers fire from raw reports.".into()),
            mouse.raw_button_input,
        )
        .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            this.edit(cx, |s| s.mouse.raw_button_input = !s.mouse.raw_button_input);
        }));

        let stat_box = |l: &'static str, v: String| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .flex_1().min_w(px(0.0))
                .p(px(11.0))
                .rounded(px(12.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .child(label(l))
                .child(div().text_size(px(18.0)).font_weight(FontWeight::BOLD).child(v))
        };
        let live_note = if mouse_connected {
            format!(
                "Live numbers come from raw mouse reports. Move the mouse to raise the rate. Total counted since start: {}. Rate goal: {}.",
                format_int(mon.mouse.total as f64),
                format_rate(mouse.requested_rate_hz)
            )
        } else {
            format!("No input source yet. The input monitor is not running. Rate goal: {}.", format_rate(mouse.requested_rate_hz))
        };
        let performance_card = card().mt(px(16.0)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(h2("Performance"))
                .child(badge("Device setting", MUTED)),
        ).child(section("Report rate — saved goal", None)).child(
            div().flex().flex_row().items_center().justify_between().gap(px(8.0)).child(rate_seg).child(apply_btn),
        ).child(
            div().mt(px(10.0)).child(note_box(
                format!(
                    "Honest limit: Noraway cannot set the report rate of your mouse. “Apply rate” saves {} Hz as your requested rate and sets it as the goal on Noraway speed. To change the real rate, open your mouse software (for example Logitech G HUB → Sensitivity → Report Rate) and choose {} Hz there.",
                    format_int(mouse.requested_rate_hz as f64),
                    format_int(mouse.requested_rate_hz as f64)
                ),
                MUTED,
            )),
        ).child(div().mt(px(12.0)).child(raw_toggle)).child(divider()).child(section("Live activity", None)).child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .child(stat_box("REPORTS/s", format_int(mon.mouse.rate as f64)))
                .child(stat_box("AVG. GAP", format_gap(mon.mouse.avg_gap_ms)))
                .child(stat_box("PEAK/s", format_int(mon.mouse.peak as f64))),
        ).child(div().mt(px(10.0)).child(sparkline_with(self.history.samples(), 0xf1f2f4, self.history.cap()))).child(
            div()
                .mt(px(8.0))
                .text_size(px(11.5))
                .text_color(c(DIM))
                .line_height(px(17.0))
                .child(live_note),
        );

        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .child(left_card)
            .child(div().flex().flex_col().w(px(430.0)).flex_shrink_0().child(devices_card).child(performance_card))
            .into_any_element()
    }
}
