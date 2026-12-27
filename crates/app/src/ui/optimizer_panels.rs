//! Optimizer screen panels: the game list, live status card, the "Active now"
//! list with Restore everything, the helper app tick list and the network
//! switches. Kept in a separate file so the screen file stays readable.

use gpui::prelude::*;
use gpui::*;
use noraway_core::optimizer::{HELPER_APPS, io_label, mem_label, phase_label};
use noraway_core::types::*;

use crate::runtime::Command;
use super::super::theme::*;
use super::super::widgets::*;
use super::super::NorawayApp;

#[path = "optimizer_banner.rs"]
mod optimizer_banner;

impl NorawayApp {
    pub(super) fn game_row(&self, cx: &mut Context<Self>, info: &GameInfo, selected_key: &str) -> AnyElement {
        let settings = self.state.optimizer_for(&info.key);
        let status = self.status_for(&info.key, &info.name, &settings);
        let selected = info.key == selected_key;
        let tone = if status.admin_required || status.phase == OptimizerPhase::Error {
            WARN
        } else if status.active {
            GOOD
        } else if settings.enabled {
            MUTED
        } else {
            DIM
        };
        let running_now = self.shared.running_games.iter().any(|k| k == &info.key);
        let sub = if !settings.enabled {
            if running_now {
                "Off · running now".to_string()
            } else {
                "Off".to_string()
            }
        } else if status.active {
            "Active now".to_string()
        } else if running_now {
            "On · running now".to_string()
        } else if let Some(src) = &info.installed {
            format!("On · Installed · {src}")
        } else if info.manual {
            "On · Added by hand".to_string()
        } else {
            "On · Not found on this PC".to_string()
        };
        let key = info.key.clone();
        div()
            .id(SharedString::from(format!("opt-game-{}", info.key)))
            .flex()
            .items_center()
            .gap(px(8.0))
            .w(px(236.0))
            .px(px(10.0))
            .py(px(7.0))
            .rounded(px(10.0))
            .bg(ca(0xffffff, 0.02))
            .border_1()
            .border_color(if selected { c(ACCENT) } else { c(BORDER_SOFT) })
            .cursor_pointer()
            .hover(|s| s.bg(c(HOVER)))
            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.optimizer_game = key.clone();
                cx.notify();
            }))
            .child(dot(tone, 7.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(info.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(c(tone))
                            .truncate()
                            .child(sub),
                    ),
            )
            .into_any_element()
    }



    /// The full game list: common games first, then more built-in games, then
    /// other games found installed on this PC.
    pub(super) fn game_list_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.optimizer_game.clone();
        let common: Vec<GameInfo> = self
            .shared
            .games
            .iter()
            .filter(|g| g.builtin && g.common)
            .cloned()
            .collect();
        let more: Vec<GameInfo> = self
            .shared
            .games
            .iter()
            .filter(|g| g.builtin && !g.common)
            .cloned()
            .collect();
        let manual_games: Vec<GameInfo> = self.shared.games.iter().filter(|g| g.manual).cloned().collect();
        let extra: Vec<GameInfo> = self
            .shared
            .games
            .iter()
            .filter(|g| !g.builtin && !g.manual)
            .cloned()
            .collect();
        let keys = self.optimizer_keys();
        let total = keys.len();
        let on_count = keys.iter().filter(|k| self.state.optimizer_for(k).enabled).count();
        let turn_all_on = btn_primary("opt-turn-all-on", "Turn all on").on_click(cx.listener(
            |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.set_all_optimizers_now(cx, true);
            },
        ));
        let turn_all_off = btn_ghost("opt-turn-all-off", "Turn all off").on_click(cx.listener(
            |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.set_all_optimizers_now(cx, false);
            },
        ));
        let mut card_el = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("All games"))
                    .child(badge(format!("{} GAMES", self.shared.games.len()), MUTED)),
            )
            .child(
                div()
                    .mt(px(6.0))
                    .text_size(px(11.5))
                    .text_color(c(MUTED))
                    .line_height(px(17.0))
                    .child(
                        "Select a game to see its switches and live status. Every game starts off: when a game starts Noraway asks “Do you want to optimize <game>?” first, and you can turn a game's optimizer on here too. Noraway finds a running game by its exe name (and folder for shared names); it never opens game files.",
                    ),
            )
            .child(
                div()
                    .mt(px(12.0))
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("{on_count} of {total} optimizer switches are on")),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(c(MUTED))
                                    .line_height(px(15.0))
                                    .child("Turn all on turns on every game's optimizer switch and applies it, the same as pressing each switch. Turn all off turns every switch off and puts back every change, the same as pressing each switch off. Extra switches (helper apps, memory trim, power plan, network) keep their own settings. No game file is touched."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .flex_shrink_0()
                            .child(turn_all_on)
                            .child(turn_all_off),
                    ),
            );
        if let Some((tone, text)) = self.optimizer_batch_note.clone() {
            card_el = card_el.child(div().mt(px(8.0)).child(note_box(text, tone)));
        }
        for (title, items) in [
            ("Common games", common),
            ("More games", more),
            ("Added by hand", manual_games),
            ("Other installed games", extra),
        ] {
            if items.is_empty() {
                continue;
            }
            let mut grid = div().flex().flex_row().flex_wrap().gap(px(6.0));
            for info in &items {
                grid = grid.child(self.game_row(cx, info, &selected));
            }
            card_el = card_el
                .child(section(title, Some(format!("{} GAMES", items.len()))))
                .child(grid);
        }
        // The selected game's cover banner sits right under the game list.
        let list = card_el.into_any_element();
        let banner = self.game_banner(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(list)
            .child(banner)
            .into_any_element()
    }



    pub(super) fn status_card(&self, status: &OptimizerStatus, settings: GameOptimizerSettings) -> AnyElement {
        let game_label = status.game_name.clone();
        let game = status.game.as_ref();
        let phase = phase_label(status);
        let mut rows: Vec<(String, String, String, &'static str)> = Vec::new();
        rows.push(("State".into(), phase, "Read from the Windows input layer".into(), ""));
        rows.push((
            format!("{game_label} process"),
            game.map(|g| format!("{} (PID {})", g.name, g.pid)).unwrap_or_else(|| "Not running".to_string()),
            "Found by process name (and folder for shared names). Game files are not opened.".into(),
            "",
        ));
        rows.push((
            "CPU priority now".into(),
            game.map(|g| {
                let now = g.priority.clone();
                if g.original_priority != now {
                    format!("{now} (was {})", g.original_priority)
                } else {
                    now
                }
            })
            .unwrap_or_else(|| format!("Goal: {} when the game starts", status.target_priority)),
            "Set with SetPriorityClass and read back from Windows".into(),
            "",
        ));
        rows.push((
            "Main thread priority".into(),
            game.map(|g| if g.thread_changed { "Above normal".to_string() } else { "Not changed".to_string() }).unwrap_or_else(|| "Not changed".to_string()),
            "Only threads that run at Normal today are raised".into(),
            "",
        ));
        rows.push((
            "I/O priority".into(),
            if settings.io_memory {
                game.map(|g| io_label(g.io_now).to_string()).unwrap_or_else(|| "Goal: High".to_string())
            } else {
                "Off".to_string()
            },
            if settings.io_memory { "NtSetInformationProcess, ProcessIoPriority".into() } else { "Turn on “Raise I/O and memory priority too”".into() },
            "",
        ));
        rows.push((
            "Memory priority".into(),
            if settings.io_memory {
                game.map(|g| mem_label(g.memory_now).to_string()).unwrap_or_else(|| "Goal: High".to_string())
            } else {
                "Off".to_string()
            },
            if settings.io_memory { "SetProcessInformation, ProcessMemoryPriority".into() } else { "Turn on “Raise I/O and memory priority too”".into() },
            "",
        ));
        rows.push((
            "Noraway app + helper".into(),
            if settings.lower_noraway {
                if game.map(|g| g.lowered_own).unwrap_or(false) {
                    "Below normal".to_string()
                } else {
                    format!("Normal until {game_label} starts")
                }
            } else {
                "Not changed".to_string()
            },
            if settings.lower_noraway {
                format!("Lowered while {game_label} runs so Noraway takes no CPU from the game")
            } else {
                "Noraway keeps Normal priority (the toggle is off)".into()
            },
            "",
        ));
        if let Some(plan) = &status.power_plan {
            rows.push((
                "Windows power plan".into(),
                if plan.wanted {
                    match &plan.original {
                        Some(orig) if !orig.is_empty() => format!("{} (was {})", plan.current, orig),
                        _ => plan.current.clone(),
                    }
                } else {
                    "Off".to_string()
                },
                if plan.wanted {
                    "Windows system power setting. The old plan goes back when the game or switch stops.".into()
                } else {
                    "Turn on “Also switch Windows to High performance power plan”".into()
                },
                "",
            ));
        }
        let sys = &self.shared.system;
        rows.push((
            "PC type".into(),
            if sys.pc_kind.is_empty() {
                "Windows only".to_string()
            } else {
                format!("{} (detected from the battery; the power plan switch uses High performance on both laptop and desktop)", sys.pc_kind)
            },
            "Read with GetSystemPowerStatus. No processor or battery settings are changed.".into(),
            "",
        ));
        rows.push((
            "Helper apps suspended".into(),
            if !settings.suspend_helpers {
                "Off".to_string()
            } else if sys.suspended.is_empty() {
                "None right now (no ticked helper app is running)".to_string()
            } else {
                format!(
                    "{} suspended: {}",
                    sys.suspended.len(),
                    sys.suspended.iter().map(|h| format!("{} (PID {})", h.name, h.pid)).collect::<Vec<_>>().join(", ")
                )
            },
            if settings.suspend_helpers {
                "NtSuspendProcess and NtResumeProcess. Only ticked helper apps; never anti-cheat or system processes.".into()
            } else {
                "Turn on “Suspend helper apps while the game runs”".into()
            },
            "",
        ));
        rows.push((
            "Memory trim".into(),
            if !settings.trim_memory {
                "Off".to_string()
            } else if sys.trimmed_count > 0 {
                format!("{} processes trimmed once at game start", sys.trimmed_count)
            } else {
                "Goal: one EmptyWorkingSet pass when the game starts".to_string()
            },
            if settings.trim_memory {
                "EmptyWorkingSet on a safe set only: no system process, anti-cheat, helper app or the game itself".into()
            } else {
                "Turn on “Trim unused memory once at game start”".into()
            },
            "",
        ));
        rows.push((
            "TCP delay (TcpNoDelay + TcpAckFrequency)".into(),
            if !settings.net_tcp_nodelay {
                "Off".to_string()
            } else if sys.net_tcp {
                "On: both values set to 1 on every interface".to_string()
            } else {
                "On when the game starts (needs admin)".to_string()
            },
            if settings.net_tcp_nodelay {
                "Windows network registry values only; the old values come back after".into()
            } else {
                "Turn on “Lower TCP delay” (off by default)".into()
            },
            "",
        ));
        rows.push((
            "NetBIOS over TCP/IP".into(),
            if !settings.net_disable_netbios {
                "Off".to_string()
            } else if sys.net_netbios {
                "Off on every interface (NetbiosOptions = 2)".to_string()
            } else {
                "Will be disabled when the game starts (needs admin)".to_string()
            },
            "Windows network registry value only; the old value comes back after".into(),
            "",
        ));
        rows.push((
            "LLMNR name lookup".into(),
            if !settings.net_disable_llmnr {
                "Off".to_string()
            } else if sys.net_llmnr {
                "Off (EnableMulticast = 0)".to_string()
            } else {
                "Will be disabled when the game starts (needs admin)".to_string()
            },
            "Windows policy registry value only; the old value comes back after".into(),
            "",
        ));

        let mut table = div().flex().flex_col().mt(px(12.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER_SOFT)).overflow_hidden();
        table = table.child(
            div()
                .flex()
                .items_center()
                .px(px(12.0))
                .py(px(7.0))
                .border_b_1()
                .border_color(c(BORDER_SOFT))
                .child(div().w(px(210.0)).flex_shrink_0().child(label("ITEM")))
                .child(div().flex_1().min_w(px(0.0)).child(label("NOW"))),
        );
        for (i, (name, value, hint, _)) in rows.iter().enumerate() {
            table = table.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .when(i % 2 == 1, |d| d.bg(ca(0xffffff, 0.015)))
                    .child(
                        div()
                            .w(px(210.0))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(name.clone()))
                            .child(div().text_size(px(10.5)).text_color(c(DIM)).line_height(px(14.0)).child(hint.clone())),
                    )
                    .child(
                        div()
                            .flex_1().min_w(px(0.0))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(status.active, |d| d.text_color(c(TEXT)))
                            .when(!status.active, |d| d.text_color(c(MUTED)))
                            .child(value.clone()),
                    ),
            );
        }

        card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2(format!("Live status · {game_label}")))
                    .child(badge("Windows input layer", if status.active { GOOD } else { DIM })),
            )
            .child(table)
            .into_any_element()
    }
    /// Clear list of what is active right now, plus one Restore everything button.
    pub(super) fn active_now_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let system = self.shared.system.clone();
        let mut items: Vec<String> = Vec::new();
        let mut lowered_own = false;
        for status in self.shared.optimizer.values() {
            if status.phase != OptimizerPhase::Active {
                continue;
            }
            if let Some(g) = &status.game {
                let mut line = format!("{}: process priority {}", status.game_name, g.priority);
                if g.original_priority != g.priority {
                    line.push_str(&format!(" (was {})", g.original_priority));
                }
                if g.thread_changed {
                    line.push_str(", main thread Above normal");
                }
                line.push_str(&format!(", PID {}", g.pid));
                items.push(line);
                if g.lowered_own {
                    lowered_own = true;
                }
            }
        }
        if lowered_own {
            items.push("Noraway app + helper: priority Below normal".to_string());
        }
        if !system.suspended.is_empty() {
            let names: Vec<String> = system
                .suspended
                .iter()
                .map(|h| format!("{} (PID {})", h.name, h.pid))
                .collect();
            items.push(format!(
                "Helper apps suspended: {}. They resume when the game closes, the switch goes off, or Noraway closes.",
                names.join(", ")
            ));
        }
        if system.trimmed_count > 0 {
            items.push(format!(
                "Unused memory trimmed once with EmptyWorkingSet: {} processes",
                system.trimmed_count
            ));
        }
        if system.power_changed {
            let orig = if system.power_original.is_empty() {
                "unknown".to_string()
            } else {
                system.power_original.clone()
            };
            let now = if system.power_now.is_empty() {
                "High performance".to_string()
            } else {
                system.power_now.clone()
            };
            items.push(format!("Windows power plan: {now} (was {orig})"));
        }
        if system.net_tcp {
            items.push("TCP delay: TcpNoDelay and TcpAckFrequency set to 1 on every interface".to_string());
        }
        if system.net_netbios {
            items.push("NetBIOS over TCP/IP: off on every interface".to_string());
        }
        if system.net_llmnr {
            items.push("LLMNR name lookup: off".to_string());
        }

        let active_count = items.len();
        let mut list = div().flex().flex_col().gap(px(6.0)).mt(px(10.0));
        if items.is_empty() {
            list = list.child(note_box(
                "Nothing is changed right now. Noraway changes nothing until you press Yes when a game starts, or turn on a switch yourself.",
                MUTED,
            ));
        } else {
            for (i, text) in items.iter().enumerate() {
                list = list.child(
                    div()
                        .id(SharedString::from(format!("opt-active-{i}")))
                        .flex()
                        .items_center()
                        .gap(px(9.0))
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(10.0))
                        .bg(c(INSET))
                        .border_1()
                        .border_color(c(BORDER_SOFT))
                        .child(dot(GOOD, 7.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(11.5))
                                .text_color(c(TEXT))
                                .line_height(px(17.0))
                                .child(text.clone()),
                        ),
                );
            }
        }
        let mut body = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(h2("Active right now"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when(!system.pc_kind.is_empty(), |d| {
                                d.child(badge(format!("{} PC", system.pc_kind.to_uppercase()), MUTED))
                            })
                            .child(badge(
                                format!("{active_count} ACTIVE"),
                                if active_count > 0 { GOOD } else { DIM },
                            )),
                    ),
            )
            .child(list);
        if system.paused {
            body = body.child(div().mt(px(9.0)).child(note_box(
                "You pressed Restore everything. Everything was put back and the optimizer is paused until the running game closes or you change a switch.",
                WARN,
            )));
        }
        let mut sys_note = system.note.clone();
        if system.admin_required && !sys_note.is_empty() {
            sys_note.push_str(" Use the admin button at the top of this tab to open the normal Windows prompt. Noraway never switches to permanent administrator mode.");
        }
        if !sys_note.is_empty() {
            body = body.child(div().mt(px(9.0)).child(note_box(sys_note, WARN)));
        }
        let restore_btn = btn_primary("opt-restore-all", "Restore everything").on_click(cx.listener(
            |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.runtime.send(Command::RestoreEverything);
                this.toast(
                    cx,
                    "Restoring every optimizer change now: priorities, helper apps, memory, power plan and network values.",
                );
            },
        ));
        let supported = crate::platform::game_detection_supported();
        body.child(
            div()
                .mt(px(10.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .text_color(c(MUTED))
                        .line_height(px(16.0))
                        .child(if supported {
                            "Restore everything puts back every change at once and pauses the optimizer until the game closes or you change a switch. Each change also goes back by itself when the game closes, the switch goes off, or Noraway closes."
                        } else {
                            "The optimizer changes Windows settings only. On this system Restore everything has nothing to undo."
                        }),
                )
                .child(restore_btn),
        )
        .into_any_element()
    }

    /// Tick list of helper apps the user can untick. Only ticked apps are ever suspended.
    pub(super) fn helper_apps_panel(
        &self,
        cx: &mut Context<Self>,
        game_key: &str,
        settings: &GameOptimizerSettings,
    ) -> AnyElement {
        let running: Vec<String> = self.shared.system.helper_running.clone();
        let mut rows = div().flex().flex_col().gap(px(6.0));
        for app in HELPER_APPS.iter() {
            let ticked = !settings.helper_skip.contains(&app.id.to_string());
            let is_running = running.iter().any(|r| r == app.id);
            let key = game_key.to_string();
            let id = app.id.to_string();
            let kind = if app.id == "explorer" {
                "Windows Explorer: the desktop and taskbar freeze while it is suspended and come back when the game closes"
            } else if app.group == HelperGroup::Browser {
                "Web browser"
            } else {
                "Game launcher"
            };
            let row = div()
                .id(SharedString::from(format!("opt-helper-{game_key}-{}", app.id)))
                .flex()
                .items_center()
                .gap(px(9.0))
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(10.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .cursor_pointer()
                .hover(|s| s.bg(c(HOVER)))
                .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let id = id.clone();
                    let key = key.clone();
                    let ticked_now = !this.state.optimizer_for(&key).helper_skip.contains(&id);
                    let id_for_change = id.clone();
                    this.update_optimizer(cx, &key, |g| {
                        if ticked_now {
                            g.helper_skip.retain(|s| s != &id_for_change);
                        } else if !g.helper_skip.contains(&id_for_change) {
                            g.helper_skip.push(id_for_change.clone());
                        }
                    });
                }))
                .child(
                    div()
                        .w(px(16.0))
                        .h(px(16.0))
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(c(if ticked { GOOD } else { BORDER_SOFT }))
                        .bg(ca(if ticked { 0x22c55e } else { 0xffffff }, if ticked { 0.20 } else { 0.03 }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(c(GOOD))
                                .child(if ticked { "✓" } else { "" }),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(app.name))
                                .when(is_running, |d| d.child(badge("RUNNING NOW", GOOD)))
                                .when(app.id == "explorer", |d| d.child(badge("TASKBAR FREEZES", WARN))),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(c(DIM))
                                .child(format!("{} · {} · {}", app.group.label(), app.exes.join(", "), kind)),
                        ),
                );
            rows = rows.child(row);
        }
        rows.into_any_element()
    }

    /// Three separate network latency switches, each off by default and reversible.
    pub(super) fn network_toggles(
        &self,
        cx: &mut Context<Self>,
        game_key: &str,
        id: &str,
        settings: &GameOptimizerSettings,
    ) -> AnyElement {
        let tcp_key = game_key.to_string();
        let tcp = toggle(
            format!("opt-nettcp-{id}"),
            "Lower TCP delay (TcpNoDelay and TcpAckFrequency = 1)",
            Some("Sets two Windows network registry values on every interface while the game runs. The old values come back when the game closes or the switch goes off. Needs administrator rights. Off by default.".to_string().into()),
            settings.net_tcp_nodelay,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let key = tcp_key.clone();
            let on = !this.state.optimizer_for(&key).net_tcp_nodelay;
            this.update_optimizer(cx, &key, |g| g.net_tcp_nodelay = on);
            this.toast(
                cx,
                if on {
                    "TCP delay tweak is on for this game. It is applied while the game runs and put back after."
                } else {
                    "TCP delay tweak is off and any value it set is put back."
                },
            );
        }));
        let nb_key = game_key.to_string();
        let netbios = toggle(
            format!("opt-netnetbios-{id}"),
            "Disable NetBIOS over TCP/IP",
            Some("Sets NetbiosOptions = 2 on every interface while the game runs. NetBIOS may be needed for old file sharing or local network names. The old value comes back after. Needs administrator rights. Off by default.".to_string().into()),
            settings.net_disable_netbios,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let key = nb_key.clone();
            let on = !this.state.optimizer_for(&key).net_disable_netbios;
            this.update_optimizer(cx, &key, |g| g.net_disable_netbios = on);
            this.toast(
                cx,
                if on {
                    "NetBIOS over TCP/IP will be off while this game runs and put back after."
                } else {
                    "NetBIOS over TCP/IP tweak is off and any value it set is put back."
                },
            );
        }));
        let llmnr_key = game_key.to_string();
        let llmnr = toggle(
            format!("opt-netllmnr-{id}"),
            "Disable LLMNR name lookup",
            Some("Sets the Windows policy value EnableMulticast = 0 while the game runs. LLMNR is a local name lookup; turning it off can give fewer small delays on some networks. The old value comes back after. Needs administrator rights. Off by default.".to_string().into()),
            settings.net_disable_llmnr,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let key = llmnr_key.clone();
            let on = !this.state.optimizer_for(&key).net_disable_llmnr;
            this.update_optimizer(cx, &key, |g| g.net_disable_llmnr = on);
            this.toast(
                cx,
                if on {
                    "LLMNR will be off while this game runs and put back after."
                } else {
                    "LLMNR tweak is off and any value it set is put back."
                },
            );
        }));
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(tcp)
            .child(netbios)
            .child(llmnr)
            .into_any_element()
    }

}
