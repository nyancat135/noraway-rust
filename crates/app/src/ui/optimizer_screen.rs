//! Optimizer screen: Fortnite and Rocket League cards, live status, Rocket League
//! tips and the auto start / auto stop description.

use gpui::prelude::*;
use gpui::*;
use noraway_core::optimizer::{io_label, mem_label, phase_label};
use noraway_core::types::*;

use crate::runtime::Command;
use super::theme::*;
use super::widgets::*;
use super::{NorawayApp, Picker};

const ROCKET_LEAGUE_TIPS: [(&str, &str); 7] = [
    (
        "Turn on Windows Game Mode",
        "Windows Settings → Gaming → Game Mode → On. Windows then gives the game a little more CPU and GPU attention.",
    ),
    (
        "Set the FPS cap and V-Sync in the game",
        "In Rocket League: Settings → Video. Try a Frame Rate Limit that matches your monitor (for example 144 or 240) and test V-Sync on and off. A stutter-free cap often feels smoother than the highest possible FPS.",
    ),
    (
        "Pick the right display mode",
        "In Rocket League: Settings → Video → Window Mode. Try Fullscreen or Borderless; keep the in-game resolution equal to your monitor resolution.",
    ),
    (
        "Close background apps",
        "Close web browsers, downloads, recorders and other heavy apps before you play, or close them when you are in a match.",
    ),
    (
        "Check your monitor refresh rate",
        "Windows Settings → System → Display → Advanced display: set the real refresh rate of your monitor (for example 144 Hz or 240 Hz).",
    ),
    (
        "Update your graphics driver",
        "Install the newest driver from NVIDIA, AMD or Intel with its own app. Driver updates often fix stutter more than any priority change.",
    ),
    (
        "Windows power plan by hand",
        "If you do not use the power plan switch in this app: Control Panel → Power Options → High performance. The Rocket League switch above can do this for you while the game runs and put the old plan back after.",
    ),
];

impl NorawayApp {
    fn update_optimizer(&mut self, cx: &mut Context<Self>, game: OptimizerGameId, f: impl FnOnce(&mut GameOptimizerSettings)) {
        self.edit(cx, |s| {
            let mut g = s.optimizer_for(game);
            f(&mut g);
            // Only Rocket League has the Windows power plan switch.
            if game != OptimizerGameId::RocketLeague {
                g.power_plan = false;
            }
            s.set_optimizer_for(game, g);
        });
        let updated = self.state.optimizer_for(game);
        self.runtime.send(Command::SetOptimizer(game, updated));
    }

    fn game_card(&mut self, cx: &mut Context<Self>, game: OptimizerGameId, settings: GameOptimizerSettings, status: &OptimizerStatus) -> AnyElement {
        let label = game.label();
        let is_rocket = game == OptimizerGameId::RocketLeague;
        let id = match game {
            OptimizerGameId::Fortnite => "fortnite",
            OptimizerGameId::RocketLeague => "rocket-league",
            OptimizerGameId::Valorant => "valorant",
            OptimizerGameId::Cs2 => "cs2",
            OptimizerGameId::Apex => "apex",
        };
        let done_count = status.actions.iter().filter(|a| a.done).count();
        let phase = phase_label(status);
        let tone = if status.admin_required || status.phase == OptimizerPhase::Error {
            WARN
        } else if status.active {
            GOOD
        } else if status.enabled {
            MUTED
        } else {
            DIM
        };

        let lede = format!(
            "While {label} runs, Noraway raises the priority of the {label} game process so Windows gives it CPU time first, and lowers its own priority so it takes no CPU from the game.{} Noraway finds the game by process name only. It puts every value back when the game closes, when the switch goes off, or when Noraway closes.",
            if is_rocket { " It can also switch the Windows power plan to High performance and put the old plan back after." } else { "" }
        );

        let enabled_toggle = toggle(
            format!("opt-enable-{id}"),
            format!("Optimize while {label} runs"),
            Some(format!("Automatic: starts when {label} starts, stops when {label} closes.").into()),
            settings.enabled,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let on = !this.state.optimizer_for(game).enabled;
            this.update_optimizer(cx, game, |g| g.enabled = on);
            this.toast(
                cx,
                if on {
                    format!("{label} optimizer is on. Noraway watches for {label} now.")
                } else {
                    format!("{label} optimizer is off. Any change made for {label} is put back.")
                },
            );
        }));

        let (safety_line, safety_note): (String, String) = match game {
            OptimizerGameId::RocketLeague => (
                "Only process priority, Noraway's own priority and (if enabled) the Windows power plan change. No Rocket League files, config or registry are touched.".to_string(),
                "No game files touched. Only process priority, Noraway's own priority and (if enabled) the Windows power plan change. No Rocket League files, config or registry are touched. Noraway does not edit, delete, move or add any file in the Rocket League folder, changes no Rocket League, Epic or Steam config or registry key, and does not inject code, hook the game, or read or write game memory. The power plan switch only selects a built-in Windows power plan and puts your old plan back after.".to_string(),
            ),
            OptimizerGameId::Fortnite => (
                "Only process priority and Noraway's own priority change. No Fortnite files, config or registry are touched.".to_string(),
                "No game files touched. Only process priority and Noraway's own priority change. No Fortnite files, config or registry are touched. Noraway does not edit, delete, move or add any file in the Fortnite folder, changes no Fortnite or Epic config or registry key, and does not inject code, hook the game, or read or write game memory.".to_string(),
            ),
            other => {
                let label = other.label();
                (
                    format!("Only process priority and Noraway's own priority change. No {label} files, config or registry are touched."),
                    format!("No game files touched. Only process priority and Noraway's own priority change. No {label} files, config or registry are touched. Noraway does not edit, delete, move or add any file in the {label} folder, changes no {label} config or registry key, and does not inject code, hook the game, or read or write game memory."),
                )
            }
        };

        let mut prio_seg = seg_group();
        for p in [OptimizerPriority::High, OptimizerPriority::AboveNormal] {
            prio_seg = prio_seg.child(seg_item(format!("opt-prio-{id}-{}", p.label()), p.label(), settings.priority == p).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.update_optimizer(cx, game, |g| g.priority = p);
                }),
            ));
        }

        let io_toggle = toggle(
            format!("opt-io-{id}"),
            "Raise I/O and memory priority too",
            Some(format!("I/O priority High and memory priority High for {label} while it runs.").into()),
            settings.io_memory,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let on = !this.state.optimizer_for(game).io_memory;
            this.update_optimizer(cx, game, |g| g.io_memory = on);
        }));
        let lower_toggle = toggle(
            format!("opt-lower-{id}"),
            "Lower Noraway's own priority while the game runs",
            Some(format!("Noraway goes to Below normal, then back when {label} closes.").into()),
            settings.lower_noraway,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let on = !this.state.optimizer_for(game).lower_noraway;
            this.update_optimizer(cx, game, |g| g.lower_noraway = on);
        }));
        let mut toggles = div().flex().flex_col().gap(px(12.0));
        toggles = toggles.child(io_toggle).child(lower_toggle);
        if is_rocket {
            toggles = toggles.child(
                toggle(
                    "opt-power-rocket-league",
                    "Also switch Windows to High performance power plan",
                    Some("Windows system power setting, not a game change. The old power plan comes back when Rocket League closes, when the switch goes off, or when Noraway closes. Usually needs administrator rights; the status row says if Windows refused it.".into()),
                    settings.power_plan,
                )
                .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let on = !this.state.rocket_league_optimizer.power_plan;
                    this.update_optimizer(cx, OptimizerGameId::RocketLeague, |g| g.power_plan = on);
                })),
            );
        }

        let mut actions = div().flex().flex_col().gap(px(7.0));
        for a in &status.actions {
            actions = actions.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .child(dot(if a.done { GOOD } else { DIM }, 7.0))
                    .child(
                        div()
                            .flex_1().min_w(px(0.0))
                            .text_size(px(11.5))
                            .text_color(if a.done { c(TEXT) } else { c(MUTED) })
                            .line_height(px(17.0))
                            .child(a.label.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if a.done { c(GOOD) } else { c(DIM) })
                            .child(if a.done { "On" } else { "Idle" }),
                    ),
            );
        }

        let note_el: AnyElement = if status.note.is_empty() {
            div().into_any_element()
        } else {
            let mut text = String::new();
            if status.note != "—" {
                text.push_str(&status.note);
            }
            // Only ask for administrator rights when Noraway does not have them.
            // When it is elevated, status.note already gives the real reason.
            if status.admin_required {
                text.push_str(" Start Noraway as administrator (right-click Noraway → “Run as administrator”), or use an elevated shortcut. Noraway keeps watching and tries again every 5 seconds.");
            }
            div().mt(px(9.0)).child(note_box(text, if status.admin_required || status.phase == OptimizerPhase::Error { WARN } else { MUTED })).into_any_element()
        };


        let defaults = if is_rocket {
            GameOptimizerSettings::from(&RocketLeagueOptimizerSettings::default())
        } else {
            GameOptimizerSettings::from(&FortniteOptimizerSettings::default())
        };
        let reset_btn = btn_small(format!("opt-reset-{id}"), "Reset defaults", true).on_click(
            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let defaults = defaults.clone();
                this.update_optimizer(cx, game, move |g| *g = defaults.clone());
                this.toast(cx, format!("{label} optimizer is back to its default settings."));
            }),
        );

        card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(h2(format!("{label} optimizer")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(reset_btn)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c(tone))
                                    .child(dot(tone, 6.0))
                                    .child(phase),
                            ),
                    ),
            )
            .child(div().mt(px(8.0)).text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(lede))
            .child(div().mt(px(12.0)).p(px(13.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER_SOFT)).child(enabled_toggle))
            .child(
                div()
                    .mt(px(8.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(7.0))
                    .child(dot(GOOD, 6.0))
                    .child(div().flex_1().min_w(px(0.0)).text_size(px(11.0)).text_color(c(MUTED)).child(safety_line)),
            )
            .child(section(&format!("{} CPU PRIORITY", label.to_uppercase()), None))
            .child(prio_seg)
            .child(div().mt(px(12.0)).flex().flex_col().gap(px(12.0)).child(toggles))
            .child(section("WHAT NORAWAY DOES WHILE ACTIVE", Some(format!("{done_count} ACTIVE"))))
            .child(div().p(px(13.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER_SOFT)).child(actions))
            .child(note_el)
            .child(div().mt(px(9.0)).child(note_box(safety_note, WARN)))
            .child(div().mt(px(9.0)).child(note_box(
                "Honest limit: raising priority can give only a small FPS or smoothness change. It does not remove CPU or GPU bottlenecks. Without administrator rights Windows can refuse the priority change or the power plan switch; the screen then says so plainly.",
                MUTED,
            )))
            .into_any_element()
    }

    fn status_card(&self, status: &OptimizerStatus, settings: GameOptimizerSettings) -> AnyElement {
        let game_label = status.game_id.label();
        let game = status.game.as_ref();
        let phase = phase_label(status);
        let mut rows: Vec<(String, String, String, &'static str)> = Vec::new();
        rows.push(("State".into(), phase, "Read from the Windows input layer".into(), ""));
        rows.push((
            format!("{game_label} process"),
            game.map(|g| format!("{} (PID {})", g.name, g.pid)).unwrap_or_else(|| "Not running".to_string()),
            "Found by process name only. No folder is scanned.".into(),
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
        if status.power_plan_supported {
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
        }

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
            .mt(px(16.0))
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

    pub fn optimizer_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut any_active = false;
        let mut cards = div().flex().flex_col().flex_1().min_w(px(0.0)).gap(px(16.0));
        let mut status_cards = div().flex().flex_col().w(px(520.0)).flex_shrink_0();
        for game in OptimizerGameId::ALL {
            let settings = self.state.optimizer_for(game);
            let status = self.shared.optimizer[game.index()].clone();
            if status.phase == OptimizerPhase::Active {
                any_active = true;
            }
            cards = cards.child(self.game_card(cx, game, settings.clone(), &status));
            status_cards = status_cards.child(self.status_card(&status, settings));
        }

        let mut tips = div().flex().flex_col().gap(px(10.0));
        for (title, body) in ROCKET_LEAGUE_TIPS {
            tips = tips.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(body)),
            );
        }
        let tips_card = card().mt(px(16.0)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(h2("Rocket League tips"))
                .child(badge("Read-only advice", MUTED)),
        ).child(
            div()
                .mt(px(6.0))
                .text_size(px(11.5))
                .text_color(c(MUTED))
                .child("Safe, reversible things you can do yourself for smoother Rocket League play. Noraway does not change any of these for you."),
        ).child(div().mt(px(10.0)).child(tips));

        let step = |strong: &'static str, text: &'static str, tone: u32| {
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(9.0))
                .child(div().mt(px(6.0)).child(dot(tone, 6.0)))
                .child(div().flex_1().min_w(px(0.0)).text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(format!("{strong} {text}")))
        };
        let steps_card = card().mt(px(16.0)).child(h2("Auto start and auto stop")).child(
            div()
                .mt(px(12.0))
                .flex()
                .flex_col()
                .gap(px(9.0))
                .child(step("Game starts:", "Noraway finds the game process by name within about 0.1 s and raises its priority (and, for Rocket League, switches the power plan if that switch is on). A small status appears here and on the chip.", if any_active { GOOD } else { DIM }))
                .child(step("Game closes:", "every changed value goes back to the original CPU, thread, I/O and memory priority, the old Windows power plan comes back (Rocket League), and Noraway's own priority comes back too.", DIM))
                .child(step("Switch goes off:", "changes for that game stop at once and the original values come back. The other game keeps its own switch and settings.", DIM))
                .child(step("Noraway closes:", "the original values are restored before the app exits and again when the input layer stops.", DIM))
                .child(step("Crash:", "while a boost is active, the original values (and the old power plan for Rocket League) are saved in noraway-state.json. The next start checks the process name and restores them if the game is still running; a saved power plan is always put back.", MUTED)),
        );

        let _ = Picker::TriggerKey;
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .w_full()
            .min_w(px(0.0))
            .child(cards)
            .child(status_cards.child(tips_card).child(steps_card))
            .into_any_element()
    }
}
