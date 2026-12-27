//! Optimizer screen cards moved out of `optimizer_screen.rs`: the selected
//! game card and the screen layout. Same `NorawayApp` impl; kept smaller so the
//! screen file stays readable.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::format_rate;
use noraway_core::games;
use noraway_core::optimizer::{HELPER_APPS, phase_label};
use noraway_core::readiness::ReadinessTone;
use noraway_core::types::*;

use crate::runtime::Command;
use super::super::theme::*;
use super::super::widgets::*;
use super::super::NorawayApp;

impl NorawayApp {
    pub(super) fn game_card(
        &mut self,
        cx: &mut Context<Self>,
        game: &GameInfo,
        settings: GameOptimizerSettings,
        status: &OptimizerStatus,
    ) -> AnyElement {
        let label = game.name.clone();
        let key = game.key.clone();
        let id = game.key.clone();
        // Profile this game loads when it opens (or the Default profile).
        let profile_picker = self.profile_picker(cx, &key, &label);
        let manual = self.state.manual_games.iter().find(|m| m.key == game.key).cloned();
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
            "While {label} runs and its optimizer is on, Noraway raises the priority of the {label} game process so Windows gives it CPU time first, and lowers its own priority so it takes no CPU from the game. Every optimizer switch starts off: when {label} starts and Noraway sees it, the app shows the game at the top of this tab and asks “Do you want to optimize {label}?”. Nothing changes until you press Yes. You can also turn on: suspend helper apps (Explorer, browsers, launchers), one safe memory trim, the Windows High performance power plan, and separate network latency tweaks. Every extra switch starts off. Noraway finds the game by process name (and folder for shared names) only. It puts every value back when the game closes, when the switch goes off, when you press Restore everything, or when Noraway closes."
        );

        let toggle_key = key.clone();
        let toggle_label = label.clone();
        let enabled_toggle = toggle(
            format!("opt-enable-{id}"),
            format!("Optimize while {label} runs"),
            Some(format!("On: Noraway optimizes {label} while it runs (you turned this switch on). Off: nothing happens; when {label} starts and Noraway sees it, the app asks first. Every switch starts off.").into()),
            settings.enabled,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let key = toggle_key.clone();
            let label = toggle_label.clone();
            let on = !this.state.optimizer_for(&key).enabled;
            this.update_optimizer(cx, &key, |g| g.enabled = on);
            this.toast(
                cx,
                if on {
                    format!("{label} optimizer is on. Noraway optimizes {label} while it runs and puts every value back when it closes.")
                } else {
                    format!("{label} optimizer is off. Any change made for {label} is put back.")
                },
            );
        }));

        let rule_note: AnyElement = match &manual {
            Some(m) => {
                let text = if m.folder.is_empty() {
                    format!("Rule: process {} (exe name only, no folder set).", m.exe)
                } else if m.exe.is_empty() {
                    format!("Rule: any game process inside {}.", m.folder)
                } else {
                    format!("Rule: process {} inside {}.", m.exe, m.folder)
                };
                div()
                    .mt(px(6.0))
                    .text_size(px(11.0))
                    .text_color(c(MUTED))
                    .line_height(px(16.0))
                    .child(format!("{text} You added this game by hand, so the rule uses only the values you typed. Noraway reads the process name and its path only; no file in the folder is opened or changed."))
                    .into_any_element()
            }
            None => div().into_any_element(),
        };
        let remove_btn: AnyElement = if manual.is_some() {
            let remove_key = key.clone();
            btn_small(format!("opt-manual-remove-{id}"), "Remove", true)
                .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.remove_manual_game(cx, &remove_key);
                }))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let safety_line = format!(
            "Only Noraway's own priority, the game process values, helper app suspend/resume, a memory trim, the Windows power plan and (if enabled) Windows network values change. No {label} files, config or registry are touched, and no anti-cheat process is ever touched."
        );
        let safety_note = format!(
            "No game files touched, and anti-cheat services are never suspended, trimmed or changed. Noraway reads only the game's folder name and exe name to find the running process; it does not edit, delete, move or add any file in the {label} folder, changes no {label} config or registry key, and does not inject code, hook the game, or read or write game memory. The extra switches change Windows only: helper apps you ticked are frozen with NtSuspendProcess and resumed with NtResumeProcess; unused memory is trimmed once with EmptyWorkingSet; the power plan is switched with powercfg and the old plan is put back; network switches change only the Windows TCP, NetBIOS and LLMNR values, save the old values and put them back. Every extra switch is off by default."
        );

        let mut prio_seg = seg_group();
        for p in [OptimizerPriority::High, OptimizerPriority::AboveNormal] {
            let key = key.clone();
            prio_seg = prio_seg.child(seg_item(format!("opt-prio-{id}-{}", p.label()), p.label(), settings.priority == p).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.update_optimizer(cx, &key, |g| g.priority = p);
                }),
            ));
        }

        let io_key = key.clone();
        let io_toggle = toggle(
            format!("opt-io-{id}"),
            "Raise I/O and memory priority too",
            Some(format!("I/O priority High and memory priority High for {label} while it runs.").into()),
            settings.io_memory,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let on = !this.state.optimizer_for(&io_key).io_memory;
            let key = io_key.clone();
            this.update_optimizer(cx, &key, |g| g.io_memory = on);
        }));
        let lower_key = key.clone();
        let lower_toggle = toggle(
            format!("opt-lower-{id}"),
            "Lower Noraway's own priority while the game runs",
            Some(format!("Noraway goes to Below normal, then back when {label} closes.").into()),
            settings.lower_noraway,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let on = !this.state.optimizer_for(&lower_key).lower_noraway;
            let key = lower_key.clone();
            this.update_optimizer(cx, &key, |g| g.lower_noraway = on);
        }));
        let power_key = key.clone();
        let power_label = label.clone();
        let power_toggle = toggle(
            format!("opt-power-{id}"),
            "Also switch Windows to High performance power plan",
            Some(format!("Windows system power setting, not a game change. The old power plan comes back when {label} closes, when the switch goes off, or when Noraway closes. Usually needs administrator rights; the status row says if Windows refused it.").into()),
            settings.power_plan,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let on = !this.state.optimizer_for(&power_key).power_plan;
            let key = power_key.clone();
            this.update_optimizer(cx, &key, |g| g.power_plan = on);
            this.toast(
                cx,
                if on {
                    format!("{power_label} optimizer will also switch the Windows power plan to High performance while it runs.")
                } else {
                    format!("{power_label} optimizer will not change the Windows power plan.")
                },
            );
        }));
        let suspend_key = key.clone();
        let suspend_label = label.clone();
        let suspend_toggle = toggle(
            format!("opt-suspend-{id}"),
            "Suspend helper apps while the game runs",
            Some(format!("Freezes the ticked helper apps below with NtSuspendProcess while {label} runs and resumes them with NtResumeProcess when it closes. Off by default. Suspending Explorer freezes the desktop and taskbar until the game closes.").into()),
            settings.suspend_helpers,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let key = suspend_key.clone();
            let on = !this.state.optimizer_for(&key).suspend_helpers;
            this.update_optimizer(cx, &key, |g| g.suspend_helpers = on);
            this.toast(
                cx,
                if on {
                    format!("{suspend_label} will suspend the ticked helper apps while it runs. Untick any app you want to keep open.")
                } else {
                    format!("{suspend_label} no longer suspends helper apps. Any suspended helper app resumes now.")
                },
            );
        }));
        let trim_key = key.clone();
        let trim_label = label.clone();
        let trim_toggle = toggle(
            format!("opt-trim-{id}"),
            "Trim unused memory once at game start (EmptyWorkingSet)",
            Some(format!("One safe pass over running user processes when {label} starts. It skips Windows system processes, anti-cheat, helper apps, {label} itself and Noraway. Off by default.").into()),
            settings.trim_memory,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let key = trim_key.clone();
            let on = !this.state.optimizer_for(&key).trim_memory;
            this.update_optimizer(cx, &key, |g| g.trim_memory = on);
            this.toast(
                cx,
                if on {
                    format!("{trim_label} optimizer will trim unused memory once when it starts.")
                } else {
                    format!("{trim_label} optimizer will not trim memory.")
                },
            );
        }));
        let toggles = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(io_toggle)
            .child(lower_toggle)
            .child(suspend_toggle)
            .child(trim_toggle)
            .child(power_toggle);
        let ticked_helpers = HELPER_APPS
            .iter()
            .filter(|a| !settings.helper_skip.iter().any(|s| s == a.id))
            .count();
        let helper_panel = self.helper_apps_panel(cx, &key, &settings);
        let network_panel = self.network_toggles(cx, &key, &id, &settings);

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

        let defaults = GameOptimizerSettings::default();
        let reset_key = key.clone();
        let reset_label = label.clone();
        let reset_btn = btn_small(format!("opt-reset-{id}"), "Reset defaults", true).on_click(
            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let defaults = defaults.clone();
                let key = reset_key.clone();
                this.update_optimizer(cx, &key, move |g| *g = defaults.clone());
                this.toast(cx, format!("{reset_label} optimizer is back to its default settings."));
            }),
        );

        let summary = if manual.is_some() {
            "Added by hand".to_string()
        } else if let Some(src) = &game.installed {
            format!("Found on this PC ({src})")
        } else if !game.builtin {
            "Found on this PC".to_string()
        } else {
            String::new()
        };
        let phase_text = if status.enabled && !summary.is_empty() {
            format!("{phase} · {summary}")
        } else {
            phase
        };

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
                            .child(remove_btn)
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
                                    .child(phase_text),
                            ),
                    ),
            )
            .child(div().mt(px(8.0)).text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(lede))
            .child(rule_note)
            .child(
                div()
                    .mt(px(10.0))
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .child(profile_picker),
            )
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
            .child(section("HELPER APPS TO SUSPEND (UNTICK ANY YOU WANT TO KEEP OPEN)", Some(format!("{ticked_helpers} TICKED"))))
            .child(
                div()
                    .mt(px(2.0))
                    .mb(px(8.0))
                    .text_size(px(11.0))
                    .text_color(c(MUTED))
                    .line_height(px(16.0))
                    .child(format!("Only these helper programs are ever suspended while {label} runs, and only when the switch above is on. Windows system services and anti-cheat services are never touched. A helper app that is not running now starts and is suspended later only if it matches the list. The app resumes when {label} closes, the switch goes off, Restore everything is pressed, or Noraway closes.")),
            )
            .child(helper_panel)
            .child(div().mt(px(14.0)).mb(px(8.0)).child(divider()))
            .child(section("NETWORK LATENCY (EACH SWITCH IS OFF BY DEFAULT)", None))
            .child(network_panel)
            .child(div().mt(px(9.0)).child(note_box(
                "Network tweaks are Windows system settings, not game changes. They need administrator rights and are put back when the game closes, the switch goes off, Restore everything is pressed, or Noraway closes. They may not help on every network; NetBIOS and LLMNR off can stop some local file sharing or device names while a game runs.",
                MUTED,
            )))
            .child(section("WHAT NORAWAY DOES WHILE ACTIVE", Some(format!("{done_count} ACTIVE"))))
            .child(div().p(px(13.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER_SOFT)).child(actions))
            .child(note_el)
            .child(div().mt(px(9.0)).child(note_box(safety_note, WARN)))
            .child(div().mt(px(9.0)).child(note_box(
                "Honest limit: raising priority, trimming memory, suspending helpers and the network tweaks can give only a small or zero change in FPS or smoothness. They do not remove CPU or GPU bottlenecks. The power plan switch needs administrator rights on most PCs, and the helper and network actions may also need them. Windows always shows its normal UAC prompt; Noraway never turns on permanent administrator mode.",
                MUTED,
            )))
            .into_any_element()
    }
}
