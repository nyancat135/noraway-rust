//! Noraway speed screen: live measured input numbers, the honest profile table
//! and the gauge.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::{format_gap, format_int, format_rate};
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::{NorawayApp, Screen};

/// No mouse report for this long: the gauge shows "Move the mouse to measure".
const IDLE_HINT_MS: f64 = 2500.0;

/// Small line under the gauge: what the number measures, or a short hint when
/// no mouse report arrived in the last few seconds (instead of a silent 0).
fn gauge_sub_label(source_raw: bool, rate: f32, idle_ms: Option<f64>) -> &'static str {
    if !source_raw {
        "no input source connected"
    } else if rate <= 0.0 && idle_ms.map(|ms| ms >= IDLE_HINT_MS).unwrap_or(true) {
        "Move the mouse to measure"
    } else {
        "measured from raw input (one event per device report)"
    }
}

fn activity_badge(status: &str) -> Div {
    let color = match status {
        "Online" => GOOD,
        "Idle" => WARN,
        _ => DIM,
    };
    badge(status.to_string(), color)
}

/// Paint one short segment as the bounding quad of a thick line. Only plain
/// axis-aligned quads are used (no GPU path tessellation), so the gauge draws
/// the same on every Windows graphics driver.
fn paint_thick_segment(window: &mut Window, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: Hsla) {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = (dx * dx + dy * dy).sqrt();
    if !(len.is_finite() && len > 0.0001) {
        return;
    }
    let half = thickness * 0.5;
    let nx = -dy / len * half;
    let ny = dx / len * half;
    let min_x = (x1 + nx).min(x1 - nx).min(x2 + nx).min(x2 - nx);
    let max_x = (x1 + nx).max(x1 - nx).max(x2 + nx).max(x2 - nx);
    let min_y = (y1 + ny).min(y1 - ny).min(y2 + ny).min(y2 - ny);
    let max_y = (y1 + ny).max(y1 - ny).max(y2 + ny).max(y2 - ny);
    if !(min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite()) {
        return;
    }
    window.paint_quad(fill(
        Bounds::new(
            point(px(min_x), px(min_y)),
            size(px((max_x - min_x).max(0.5)), px((max_y - min_y).max(0.5))),
        ),
        color,
    ));
}

/// Paint an arc band (radians, 0 = right, PI = left, upper half circle) as a
/// chain of short overlapping segments, each drawn as a plain quad.
fn paint_arc_band(window: &mut Window, cx: f32, cy: f32, r: f32, from: f32, to: f32, thickness: f32, color: Hsla) {
    let span = to - from;
    if !(span.is_finite() && r.is_finite() && cx.is_finite() && cy.is_finite()) || span.abs() < 0.0005 {
        return;
    }
    let steps = ((span.abs() * r / 2.5).ceil() as usize).clamp(1, 400);
    let step = span / steps as f32;
    let mut prev = (cx + from.cos() * r, cy - from.sin() * r);
    for i in 1..=steps {
        let a = from + step * i as f32;
        let next = (cx + a.cos() * r, cy - a.sin() * r);
        paint_thick_segment(window, prev.0, prev.1, next.0, next.1, thickness, color);
        prev = next;
    }
}

/// Half-circle gauge: ticks, background arc, live arc and the rate in the middle.
/// Draws with plain quads only (no `PathBuilder` / `paint_path`), the same way
/// the activity sparkline draws, so it shows on every Windows GPU driver.
fn gauge(rate: f32, target: f32, caption: &'static str, sub: String) -> AnyElement {
    let frac = if target.is_finite() && rate.is_finite() && target > 0.0 {
        (rate / target).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let number = format_int(rate as f64);
    let target_text = format!("target {}", format_rate(target));
    div()
        .relative()
        .w(px(340.0))
        .h(px(200.0))
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _, window, _cx| {
                    let bw = bounds.size.width.as_f32();
                    let bh = bounds.size.height.as_f32();
                    if !(bw.is_finite() && bh.is_finite()) || bw < 2.0 || bh < 2.0 {
                        return;
                    }
                    let cx = bounds.origin.x.as_f32() + bw / 2.0;
                    let cy = bounds.origin.y.as_f32() + 158.0;
                    let r = 118.0f32;
                    // ticks
                    for i in 0..=30 {
                        let a = std::f32::consts::PI - (i as f32 / 30.0) * std::f32::consts::PI;
                        let major = i % 5 == 0;
                        let r1 = r + 10.0;
                        let r2 = r + if major { 19.0 } else { 14.0 };
                        let color = if (i as f32 / 30.0) <= frac { c(ACCENT) } else { c(0x3a3b42) };
                        paint_thick_segment(
                            window,
                            cx + a.cos() * r1,
                            cy - a.sin() * r1,
                            cx + a.cos() * r2,
                            cy - a.sin() * r2,
                            if major { 2.0 } else { 1.3 },
                            color,
                        );
                    }
                    // background arc
                    paint_arc_band(window, cx, cy, r, std::f32::consts::PI, 0.0, 14.0, c(0x232429));
                    // live arc
                    if frac > 0.004 {
                        let a_end = std::f32::consts::PI * (1.0 - frac);
                        paint_arc_band(window, cx, cy, r, std::f32::consts::PI, a_end, 14.0, c(ACCENT));
                    }
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top(px(84.0))
                .left(px(0.0))
                .right(px(0.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_end()
                        .gap(px(4.0))
                        .child(div().text_size(px(40.0)).font_weight(FontWeight::BOLD).line_height(px(42.0)).child(number))
                        .child(
                            div()
                                .pb(px(6.0))
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(MUTED))
                                .child("Hz"),
                        ),
                )
                .child(label(caption))
                .child(div().text_size(px(11.0)).text_color(c(DIM)).child(target_text)),
        )
        .child(
            div()
                .absolute()
                .bottom(px(2.0))
                .left(px(0.0))
                .right(px(0.0))
                .flex()
                .justify_center()
                .child(div().text_size(px(11.0)).text_color(c(MUTED)).text_center().child(sub)),
        )
        .into_any_element()
}

impl NorawayApp {
    /// Start the 100 ms redraw timer once per app run. It only wakes the UI
    /// while the Speed tab is open; the input sampler itself runs from app
    /// start (Windows: Raw Input monitor, Linux: evdev monitor).
    fn ensure_speed_ticker(cx: &mut Context<Self>) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let alive = this
                    .update(cx, |app, cx| {
                        if app.screen == Screen::Speed {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn speed_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // Redraw 10 times a second while this page is open: the gauge needle
        // follows the live rate and the idle hint appears on time.
        Self::ensure_speed_ticker(cx);
        let mon = self.shared.monitor.clone();
        let speed = self.shared.speed.clone();
        let gamepads = self.shared.gamepads.clone();
        let target: f32 = if self.state.optimize { SAMPLING_TARGET_OPTIMIZED as f32 } else { self.state.mouse.requested_rate_hz as f32 };
        // The live value and the target are both in Hz (mouse reports per second).
        let source_label = gauge_sub_label(mon.source.is_raw(), mon.mouse.rate, mon.mouse_idle_ms);

        let mice: Vec<InputDevice> = mon.devices.iter().filter(|d| d.kind == DeviceKind::Mouse).cloned().collect();
        let keys: Vec<InputDevice> = mon.devices.iter().filter(|d| d.kind == DeviceKind::Keyboard).cloned().collect();
        let detected_mouse = mice.iter().find(|d| d.active).or_else(|| mice.first()).cloned();
        let detected_keyboard = keys.iter().find(|d| d.active).or_else(|| keys.first()).cloned();

        // ----- profile rows -----
        let timer_now = if speed.timer_period_ms.is_some() {
            format!(
                "{} ms ticks",
                speed.timer_resolution_ms.map(|v| format!("{v:.3}")).unwrap_or_else(|| "—".to_string())
            )
        } else {
            if cfg!(windows) { "Windows default" } else { "System default" }.to_string()
        };
        let rows: [(&'static str, String, &'static str, &'static str, String); 5] = [
            ("Timer resolution", "Windows default".into(), "0.5 ms ticks (1 ms period)", "APPLIED", timer_now),
            ("Input priority", "Normal".into(), "High", "APPLIED", speed.priority.clone()),
            ("Input filter", format!("{FILTER_SAVED_MS} ms"), "0 ms", "APPLIED", format!("{} ms", speed.filter_ms)),
            (
                "Sampling target",
                format!("{} Hz", format_int(self.state.mouse.requested_rate_hz as f64)),
                "2,000 Hz",
                "GUIDE",
                "gauge goal only".into(),
            ),
            ("Trigger travel", "30 %".into(), "8 %", "DEVICE", "mouse software only".into()),
        ];

        let mut table = div().flex().flex_col().gap(px(0.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER_SOFT)).overflow_hidden();
        let head = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(13.0))
            .py(px(8.0))
            .border_b_1()
            .border_color(c(BORDER_SOFT))
            .child(div().w(px(150.0)).flex_shrink_0().child(label("PROFILE")))
            .child(div().w(px(170.0)).flex_shrink_0().child(label("SAVED")))
            .child(div().flex_1().child(label("OPTIMIZED")));
        table = table.child(head);
        for (i, (name, saved, optimized, kind, now)) in rows.iter().enumerate() {
            let kind_color = match *kind {
                "APPLIED" => GOOD,
                "GUIDE" => WARN,
                _ => 0x8ab4f8,
            };
            table = table.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(13.0))
                    .py(px(8.0))
                    .when(i % 2 == 1, |d| d.bg(ca(0xffffff, 0.015)))
                    .child(
                        div()
                            .w(px(150.0))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(*name))
                            .child(div().text_size(px(10.5)).text_color(c(DIM)).child(format!("now: {now}"))),
                    )
                    .child(div().w(px(170.0)).flex_shrink_0().text_size(px(12.0)).text_color(c(MUTED)).child(saved.clone()))
                    .child(
                        div()
                            .flex_1().min_w(px(0.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .when(speed.optimized, |d| d.text_color(c(TEXT)))
                                    .when(!speed.optimized, |d| d.text_color(c(MUTED)))
                                    .child(*optimized),
                            )
                            .child(badge(*kind, kind_color)),
                    ),
            );
        }

        let optimize_label = if speed.optimized { "Optimized" } else { "Optimize" };
        let optimize_btn = if speed.optimized { btn_ghost("speed-optimize", optimize_label) } else { btn_primary("speed-optimize", optimize_label) }.on_click(
            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                if this.state.optimize {
                    return;
                }
                this.prev_rate = Some(this.shared.monitor.mouse.rate);
                this.edit(cx, |s| s.optimize = true);
                this.runtime.send(crate::runtime::Command::SetSpeed(true));
                if cfg!(windows) {
                    this.toast(cx, "Optimize profile applied: 1 ms timer period, High priority, 0 ms input filter.");
                } else {
                    this.toast(cx, "Optimize pressed: on Linux Noraway raises its own priority only. See the note below.");
                }
            }),
        );
        let revert_btn = btn_ghost("speed-revert", "Revert changes").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            if !this.state.optimize {
                return;
            }
            let saved_hz = this.state.mouse.requested_rate_hz;
            this.edit(cx, |s| s.optimize = false);
            this.runtime.send(crate::runtime::Command::SetSpeed(false));
            this.toast(cx, format!("Changes reverted. Sampling goal is back to {saved_hz} Hz."));
        }));

        let profile_chip = div()
            .flex()
            .items_center()
            .gap(px(7.0))
            .child(dot(if speed.applied { GOOD } else { DIM }, 7.0))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if speed.applied { c(GOOD) } else { c(MUTED) })
                    .child(if speed.applied {
                        "Profile applied"
                    } else if speed.optimized {
                        "Waiting for the input layer"
                    } else {
                        "Default profile"
                    }),
            );
        let speed_now = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .mt(px(4.0))
            .child(profile_chip)
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(c(DIM))
                    .child(format!(
                        "Now: timer {} · priority {} · filter {} ms",
                        speed.timer_period_ms.map(|p| format!("{p} ms period")).unwrap_or_else(|| "default".to_string()),
                        speed.priority,
                        speed.filter_ms
                    )),
            );

        let speed_note: AnyElement = if speed.note.is_empty() {
            div().into_any_element()
        } else {
            div().mt(px(9.0)).child(note_box(speed.note.clone(), MUTED)).into_any_element()
        };

        let left_card = card()
            .flex_1().min_w(px(0.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Noraway sampling"))
                    .child(optimize_btn),
            )
            .child(div().flex().justify_center().mt(px(4.0)).child(gauge(mon.mouse.rate, target, "LIVE INPUT RATE", source_label.to_string())))
            .child(speed_now)
            .child(section("Profile · saved · optimized", None))
            .child(table)
            .child(
                div().mt(px(12.0)).flex().flex_col().gap(px(8.0)).child(note_box(
                    "Applied for real on Windows: 1 ms timer period (Windows timer ticks 0.5 ms), High priority for the Noraway app, raw input monitoring, and a 0 ms trigger filter. On Linux: process priority only; the timer period and the input filter are Windows only. Each one is measured above as “Now”.",
                    MUTED,
                ))
                .child(note_box(
                    "Guide only: Noraway cannot change mouse hardware. Sampling target, report rate and trigger travel are settings for your mouse software (for example Logitech G HUB). Noraway does not overclock anything.",
                    WARN,
                ))
                .child(speed_note),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .mt(px(12.0))
                    .child(revert_btn),
            );

        // ----- right column -----
        let helper_ok = mon.helper_connected;
        let helper_text = if helper_ok {
            "Raw Input monitor running".to_string()
        } else {
            mon.helper_error.clone().unwrap_or_else(|| "Input monitor not running".to_string())
        };
        let stat_box = |l: &'static str, v: String, sub: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .flex_1()
                .p(px(11.0))
                .rounded(px(12.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .child(label(l))
                .child(div().text_size(px(18.0)).font_weight(FontWeight::BOLD).child(v))
                .child(div().text_size(px(10.5)).text_color(c(DIM)).child(sub))
        };
        let perf_card = card().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(h2("Sampling performance"))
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
        ).child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .mt(px(12.0))
                .child(stat_box("PREVIOUS RATE", self.prev_rate.map(|r| format_rate(r)).unwrap_or_else(|| "—".to_string()), "before the last Optimize"))
                .child(stat_box("CURRENT TARGET", format_rate(target), "gauge goal"))
                .child(stat_box("AVG. CHECK INTERVAL", format_gap(mon.mouse.avg_gap_ms), "between mouse reports")),
        ).child(
            div()
                .mt(px(9.0))
                .text_size(px(11.5))
                .text_color(c(DIM))
                .line_height(px(17.0))
                .child(format!(
                    "Peak mouse rate {} · {} mouse reports and {} key reports counted since start or last reset.",
                    format_rate(mon.mouse.peak as f32),
                    format_int(mon.mouse.total as f64),
                    format_int(mon.keyboard.total as f64)
                )),
        );

        // Device activity table
        let status_for = |stat: &RateStat| -> &'static str {
            if !mon.source.is_raw() {
                "Offline"
            } else if stat.rate > 0.0 {
                "Online"
            } else {
                "Idle"
            }
        };
        let pad_status = |connected: bool, _rate: f32, has_event: bool| -> &'static str {
            if !connected {
                "Offline"
            } else if has_event {
                "Online"
            } else {
                "Idle"
            }
        };
        let activity_row = |name: &'static str, sub: Option<String>, stat: &RateStat, status: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(7.0))
                .border_b_1()
                .border_color(c(BORDER_SOFT))
                .child(
                    div()
                        .flex_1().min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(name))
                        .when_some(sub, |d, s| d.child(div().text_size(px(10.5)).text_color(c(DIM)).truncate().child(s))),
                )
                .child(div().w(px(74.0)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(format_int(stat.rate as f64)))
                .child(div().w(px(82.0)).text_size(px(12.0)).text_color(c(MUTED)).child(format_gap(stat.avg_gap_ms)))
                .child(div().w(px(74.0)).text_size(px(12.0)).text_color(c(MUTED)).child(format_int(stat.peak as f64)))
                .child(div().w(px(70.0)).flex().justify_end().child(activity_badge(status)))
        };
        let act_head = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(10.0))
            .py(px(7.0))
            .border_b_1()
            .border_color(c(BORDER_SOFT))
            .child(div().flex_1().child(label("DEVICE")))
            .child(div().w(px(74.0)).child(label("LIVE/s")))
            .child(div().w(px(82.0)).child(label("AVG. GAP")))
            .child(div().w(px(74.0)).child(label("PEAK/s")))
            .child(div().w(px(70.0)).flex().justify_end().child(label("STATUS")));
        let kb_stat = RateStat {
            rate: gamepads.xbox.rate,
            avg_gap_ms: gamepads.xbox.avg_gap_ms,
            peak: gamepads.xbox.peak,
            total: gamepads.xbox.total,
            last_event_at: gamepads.xbox.last_event_at,
        };
        let ps_stat = RateStat {
            rate: gamepads.playstation.rate,
            avg_gap_ms: gamepads.playstation.avg_gap_ms,
            peak: gamepads.playstation.peak,
            total: gamepads.playstation.total,
            last_event_at: gamepads.playstation.last_event_at,
        };
        let activity_card = card()
            .mt(px(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Device activity"))
                    .child(btn_small("reset-stats", "Reset stats", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        this.history.clear();
                        this.runtime.send(crate::runtime::Command::ResetStats);
                        this.toast(cx, "Stats reset.");
                    }))),
            )
            .child(
                div()
                    .mt(px(12.0))
                    .rounded(px(12.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .overflow_hidden()
                    .child(act_head)
                    .child(activity_row("Mouse", detected_mouse.map(|d| d.name), &mon.mouse, status_for(&mon.mouse)))
                    .child(activity_row("Keyboard", detected_keyboard.map(|d| d.name), &mon.keyboard, status_for(&mon.keyboard)))
                    .child(activity_row(
                        "Xbox",
                        Some("XInput controllers".to_string()),
                        &kb_stat,
                        pad_status(gamepads.xbox.connected, gamepads.xbox.rate, gamepads.xbox.rate > 0.0),
                    ))
                    .child(activity_row(
                        "PlayStation",
                        Some("not read by XInput".to_string()),
                        &ps_stat,
                        pad_status(gamepads.playstation.connected, gamepads.playstation.rate, gamepads.playstation.rate > 0.0),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mt(px(12.0))
                    .child(label("MOUSE + KEYBOARD ACTIVITY — LAST 60 SECONDS"))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(MUTED))
                            .child(format!("now {} · peak {} · avg {}", format_rate(mon.mouse.rate), format_rate(self.history.peak()), format_rate(self.history.average()))),
                    ),
            )
            .child(div().mt(px(6.0)).child(sparkline_with(self.history.samples(), 0xf1f2f4, self.history.cap())))
            .child(
                div()
                    .mt(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(DIM))
                            .line_height(px(17.0))
                            .child("Numbers come from one raw input report per device event. Move the mouse to see the rate; a 1000 Hz mouse reports about 1,000 events per second while it moves."),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(DIM))
                            .line_height(px(17.0))
                            .child("Xbox and PlayStation rows count real button presses from the controller. Xbox-compatible pads are read through XInput; PlayStation and Switch pads are not reported as their own family, so the PlayStation row shows “Offline” unless a tool exposes the pad as an Xbox controller."),
                    ),
            );

        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .child(left_card)
            .child(div().flex().flex_col().w(relative(0.38)).min_w(px(480.0)).max_w(px(760.0)).flex_shrink_0().child(perf_card).child(activity_card))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    // Only the helper: `use super::*` would also pull in GPUI's own `test` macro.
    use super::gauge_sub_label;

    #[test]
    fn gauge_shows_hint_when_no_mouse_report_arrived_recently() {
        // No report yet: hint instead of a silent 0.
        assert_eq!(gauge_sub_label(true, 0.0, None), "Move the mouse to measure");
        // Idle for 3 seconds: hint.
        assert_eq!(gauge_sub_label(true, 0.0, Some(3000.0)), "Move the mouse to measure");
        // Idle for 1 second with the needle already at 0: still the normal line.
        assert_eq!(
            gauge_sub_label(true, 0.0, Some(1000.0)),
            "measured from raw input (one event per device report)"
        );
        // Live input: normal line.
        assert_eq!(
            gauge_sub_label(true, 1000.0, Some(0.0)),
            "measured from raw input (one event per device report)"
        );
        // No input source: says so.
        assert_eq!(gauge_sub_label(false, 0.0, None), "no input source connected");
    }
}
