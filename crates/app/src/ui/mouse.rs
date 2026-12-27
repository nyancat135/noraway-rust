//! Mouse screen: mouse picture, devices card, performance goal, built-in mouse
//! tests and live activity.

use gpui::prelude::*;
use gpui::*;
use noraway_core::device_tests::{click_test_text, polling_rate_goal_line, polling_rate_text};
use noraway_core::format::{format_gap, format_int, format_rate};
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::NorawayApp;

impl NorawayApp {
    pub fn mouse_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mouse = self.state.mouse.clone();
        let mon = self.shared.monitor.clone();
        let mouse_connected = mon.source.is_raw();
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
            .child(art);

        let device_note = note_box(
            "Device performance is set in your mouse software. Report rate, debounce time and trigger travel live in the mouse firmware (for example Logitech G HUB → Sensitivity → Report Rate). Noraway cannot change them. It measures the rate that really arrives and shows it in Live activity and on Noraway speed.",
            MUTED,
        );

        let left_card = card()
            .flex_1().min_w(px(0.0))
            .child(card_head)
            .child(stage)
            .child(div().mt(px(12.0)).child(device_note));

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
        ).child(divider()).child(section("Live activity", None)).child(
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

        // ----- mouse tests: polling rate check and double-click test -----
        let click = self.shared.click_test.clone();
        let win_raw = cfg!(windows) && mon.source.is_raw();
        let poll_text = if win_raw {
            polling_rate_text(mon.mouse_polling_hz, mon.mouse_polling_samples)
        } else if mon.source.is_raw() {
            "The polling rate check reads Raw Input on Windows. On Linux the live rate is shown on Noraway speed.".to_string()
        } else {
            "No input source yet. Move the mouse on Windows to measure the report rate.".to_string()
        };
        let poll_goal = if win_raw {
            polling_rate_goal_line(mon.mouse_polling_hz, mouse.requested_rate_hz)
        } else {
            format!("Saved rate goal: {} Hz.", mouse.requested_rate_hz)
        };
        let click_badge = if click.double_hits > 0 {
            badge(format!("{} DOUBLE HIT{}", click.double_hits, if click.double_hits == 1 { "" } else { "S" }), WARN)
        } else if click.presses >= 5 {
            badge("NO DOUBLE HITS", GOOD)
        } else {
            badge("PRESS LEFT CLICK", MUTED)
        };
        let tests_card = card()
            .mt(px(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Mouse tests"))
                    .child(
                        btn_small("mouse-tests-reset", "Reset tests", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            this.runtime.send(crate::runtime::Command::ResetDeviceTests);
                            this.toast(cx, "Mouse tests reset. Move the mouse, then click to test again.");
                        })),
                    ),
            )
            .child(section("Polling rate check", Some("from raw report timing".into())))
            .child(
                div()
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_size(px(15.0)).font_weight(FontWeight::BOLD).child(poll_text))
                    .child(div().text_size(px(11.5)).text_color(c(MUTED)).child(poll_goal))
                    .child(div().text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child("Move the mouse in circles for a second. Noraway measures the gaps between the mouse reports; the middle value gives the rate. Windows and USB add small jitter, so the number can be a little off.")),
            )
            .child(section("Double-click test", None))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(stat_box("PRESSES", format_int(click.presses as f64)))
                    .child(stat_box("DOUBLE HITS", format_int(click.double_hits as f64))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .mt(px(8.0))
                    .child(stat_box("SHORTEST GAP", click.shortest_gap_ms.map(|v| format!("{v:.0} ms")).unwrap_or_else(|| "—".to_string())))
                    .child(stat_box("SHORTEST PRESS", click.shortest_press_ms.map(|v| format!("{v:.0} ms")).unwrap_or_else(|| "—".to_string()))),
            )
            .child(
                div()
                    .mt(px(10.0))
                    .flex()
                    .items_start()
                    .gap(px(8.0))
                    .child(click_badge)
                    .child(div().flex_1().min_w(px(0.0)).text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(click_test_text(&click))),
            )
            .child(div().mt(px(8.0)).text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child("Press left click about 10 times at a normal speed. A double hit means two presses came under 40 ms apart with a release in between, and the first press was shorter than 80 ms. That looks like one click sent twice by a worn switch. Nothing is changed on the mouse. Reset tests clears both tests."));

        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .child(left_card)
            .child(div().flex().flex_col().w(relative(0.36)).min_w(px(430.0)).max_w(px(700.0)).flex_shrink_0().child(devices_card).child(performance_card).child(tests_card))
            .into_any_element()
    }
}
