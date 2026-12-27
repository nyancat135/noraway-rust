//! Optimizer screen: installed-game scan, the full game list (common games
//! first), the selected game's card, live status, session log, PC readiness
//! check and tips.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::format_rate;
use noraway_core::games;
use noraway_core::optimizer::{HELPER_APPS, empty_optimizer_status, phase_label};
use noraway_core::readiness::ReadinessTone;
use noraway_core::types::*;

#[path = "optimizer_panels.rs"]
mod optimizer_panels;

use crate::runtime::Command;
use super::theme::*;
use super::widgets::*;
use super::{Field, FieldStyle, NorawayApp};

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
        "If you do not use the power plan switch in this app: Control Panel → Power Options → High performance. The game card below can do this for you while a game runs and put the old plan back after.",
    ),
];

impl NorawayApp {
    /// Remember answers for running games and ask once per game start. An
    /// answer is kept only while that game runs, so the next launch asks again.
    pub fn poll_optimizer_ask(&mut self, cx: &mut Context<Self>) {
        let running = self.shared.running_games.clone();
        let mut changed = self.optimizer_ask.sync(&running);
        for key in &running {
            // A switch the user turned on by hand needs no question.
            if !self.optimizer_ask.is_answered(key) && self.state.optimizer_for(key).enabled {
                self.optimizer_ask.answer(key);
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Answer the question "Do you want to optimize <game>?". Yes turns the
    /// optimizer switches for that game on; No changes nothing and the
    /// question is not asked again for this running session.
    pub fn answer_optimizer_ask(&mut self, cx: &mut Context<Self>, key: &str, yes: bool) {
        self.optimizer_ask.answer(key);
        let name = self.game_name(key);
        if yes {
            let key = key.to_string();
            self.update_optimizer(cx, &key, |g| g.enabled = true);
            self.toast(
                cx,
                format!("Yes: {name} optimizer is on. Noraway optimizes {name} while it runs and puts every value back when it closes."),
            );
        } else {
            cx.notify();
            self.toast(
                cx,
                format!("No changes made. Noraway will not ask again for {name} this session."),
            );
        }
    }

    /// "Turn all on" and "Turn all off": set every game's optimizer switch at
    /// once, the same as pressing each switch. Each switch goes to the watcher
    /// so a running game is optimized or put back now, and Active right now
    /// and Restore everything stay correct. Shows what changed in the All
    /// games card and in a toast.
    pub fn set_all_optimizers_now(&mut self, cx: &mut Context<Self>, on: bool) {
        let keys = self.optimizer_keys();
        let total = keys.len();
        let running: Vec<String> = self
            .shared
            .running_games
            .iter()
            .filter(|k| keys.iter().any(|key| key == *k))
            .map(|k| self.game_name(k))
            .collect();
        let changed = noraway_core::optimizer::set_all_optimizers(&mut self.state, &keys, on);
        self.after_change(cx);
        for key in &keys {
            let settings = self.state.optimizer_for(key);
            self.runtime.send(Command::SetOptimizer(key.clone(), settings));
        }
        if on {
            // A switch that is on needs no question for a running game.
            self.poll_optimizer_ask(cx);
        }
        let running_text = if running.is_empty() {
            if on {
                "No game is running now. Each game is optimized when it starts.".to_string()
            } else {
                "No game is running now, so nothing was active to undo.".to_string()
            }
        } else {
            let names = running.join(", ");
            let them = if running.len() == 1 { "it" } else { "them" };
            if on {
                format!("Running now: {names}. Noraway optimizes {them} now; every change is listed in Active right now.")
            } else {
                format!("Running now: {names}. Every change for {them} was put back; Active right now lists what is left.")
            }
        };
        let (tone, text) = if on {
            if changed == 0 {
                (
                    MUTED,
                    format!("Turn all on: all {total} optimizer switches were already on. Nothing changed."),
                )
            } else if changed == total {
                (
                    GOOD,
                    format!("Turn all on: all {total} optimizer switches are now on. {running_text}"),
                )
            } else {
                (
                    GOOD,
                    format!("Turn all on: {changed} switches turned on; all {total} are on now. {running_text}"),
                )
            }
        } else if changed == 0 {
            (
                MUTED,
                format!("Turn all off: all {total} optimizer switches were already off. Nothing changed."),
            )
        } else if changed == total {
            (
                GOOD,
                format!("Turn all off: all {total} optimizer switches are now off. {running_text}"),
            )
        } else {
            (
                GOOD,
                format!("Turn all off: {changed} switches turned off; all {total} are off now. {running_text}"),
            )
        };
        self.optimizer_batch_note = Some((tone, text.clone()));
        self.toast(cx, text);
    }

    pub(super) fn update_optimizer(&mut self, cx: &mut Context<Self>, game: &str, f: impl FnOnce(&mut GameOptimizerSettings)) {
        let key = game.to_string();
        self.edit(cx, |s| {
            let mut g = s.optimizer_for(&key);
            f(&mut g);
            s.set_optimizer_for(&key, g);
        });
        let updated = self.state.optimizer_for(game);
        self.runtime.send(Command::SetOptimizer(game.to_string(), updated));
    }

    pub(super) fn status_for(&self, key: &str, name: &str, settings: &GameOptimizerSettings) -> OptimizerStatus {
        self.shared
            .optimizer
            .get(key)
            .cloned()
            .unwrap_or_else(|| empty_optimizer_status(key, name, settings))
    }

    /// Add a game by hand (name, exe and folder). It gets a card, a switch and
    /// the same watcher rules as every other game, scan or no scan.
    fn add_manual_game(&mut self, cx: &mut Context<Self>) {
        let (name, exe, folder) = match games::clean_manual_input(&self.manual_name, &self.manual_exe, &self.manual_folder) {
            Ok(values) => values,
            Err(msg) => {
                self.toast(cx, msg);
                return;
            }
        };
        if let Some(spec) = games::catalog_has_name(&name) {
            self.optimizer_game = spec.key.to_string();
            self.toast(
                cx,
                format!("{} is already in the built-in game list. Pick its card under All games.", spec.name),
            );
            return;
        }
        if let Some(existing) = self
            .state
            .manual_games
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(&name) && m.exe.eq_ignore_ascii_case(&exe) && m.folder.eq_ignore_ascii_case(&folder))
            .cloned()
        {
            self.optimizer_game = existing.key.clone();
            self.toast(cx, format!("{} is already added by hand.", existing.name));
            return;
        }
        let mut taken: Vec<String> = games::CATALOG.iter().map(|g| g.key.to_string()).collect();
        taken.extend(self.state.manual_games.iter().map(|m| m.key.clone()));
        let key = games::manual_key(&name, &taken);
        let game = games::ManualGame {
            key: key.clone(),
            name: name.clone(),
            exe: exe.clone(),
            folder: folder.clone(),
        };
        self.manual_name.clear();
        self.manual_exe.clear();
        self.manual_folder.clear();
        self.editing = None;
        self.optimizer_game = key.clone();
        self.edit(cx, |s| s.manual_games.push(game));
        self.sync_manual_games();
        let settings = self.state.optimizer_for(&key);
        self.runtime.send(Command::SetOptimizer(key.clone(), settings));
        let where_text = if folder.is_empty() {
            format!("by exe name {exe} (no folder set)")
        } else {
            format!("by exe name {exe} inside {folder}")
        };
        self.toast(
            cx,
            format!("{name} added. Noraway now watches for it {where_text}. No game file is touched."),
        );
    }

    /// Remove a hand-added game from the list. Its optimizer switch entry goes too.
    fn remove_manual_game(&mut self, cx: &mut Context<Self>, key: &str) {
        let Some(game) = self.state.manual_games.iter().find(|m| m.key == key).cloned() else {
            return;
        };
        let gone = key.to_string();
        self.edit(cx, |s| {
            s.manual_games.retain(|m| m.key != gone);
            s.optimizer_games.remove(&gone);
            s.optimizer_pending.remove(&gone);
            s.game_profiles.remove(&gone);
        });
        if self.optimizer_game == key {
            self.optimizer_game = "fortnite".to_string();
        }
        self.sync_manual_games();
        self.toast(
            cx,
            format!("{} removed from the hand-added list. Any change made for it is put back.", game.name),
        );
    }

    /// Installed games found on this PC (Steam, Epic Games, common folders and
    /// the Windows app list) with a quick on/off switch per game.
    fn installed_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let supported = crate::platform::game_detection_supported();
        let installed: Vec<GameInfo> = self
            .shared
            .games
            .iter()
            .filter(|g| g.installed.is_some() && !g.manual)
            .cloned()
            .collect();
        let scan_btn = btn_small("opt-scan-again", "Scan for installed games", true).on_click(
            cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.runtime.send(Command::ScanGames);
                this.toast(
                    cx,
                    "Scanning your installed games. Noraway reads game lists and folder names only and changes nothing.",
                );
            }),
        );
        let mut list = div().flex().flex_col().gap(px(6.0)).mt(px(10.0));
        if installed.is_empty() {
            list = list.child(note_box(
                if supported {
                    "No installed games found yet. Press “Scan for installed games”. Noraway reads your Steam and Epic game lists and a few common game folders (names and folders only, read-only)."
                } else {
                    "The installed-game scan is in the Windows build only. On this system nothing is found; the built-in game list below still works on Windows."
                },
                MUTED,
            ));
        }
        let mut on_count = 0usize;
        for info in &installed {
            let key = info.key.clone();
            let name = info.name.clone();
            let src = info.installed.clone().unwrap_or_default();
            let settings = self.state.optimizer_for(&info.key);
            let status = self.status_for(&info.key, &info.name, &settings);
            if settings.enabled {
                on_count += 1;
            }
            let tone = if status.admin_required || status.phase == OptimizerPhase::Error {
                WARN
            } else if status.active {
                GOOD
            } else if settings.enabled {
                MUTED
            } else {
                DIM
            };
            let phase = if !settings.enabled {
                "Off".to_string()
            } else {
                phase_label(&status)
            };
            let toggle_key = key.clone();
            let toggle_name = name.clone();
            let toggle_btn = btn_small(
                format!("opt-installed-toggle-{key}"),
                if settings.enabled { "Turn off" } else { "Turn on" },
                !settings.enabled,
            )
            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let on = !this.state.optimizer_for(&toggle_key).enabled;
                this.update_optimizer(cx, &toggle_key, |g| g.enabled = on);
                this.optimizer_game = toggle_key.clone();
                this.toast(
                    cx,
                    if on {
                        format!("{toggle_name} optimizer is on. Noraway optimizes {toggle_name} while it runs.")
                    } else {
                        format!("{toggle_name} optimizer is off. Any change made for {toggle_name} is put back.")
                    },
                );
            }));
            list = list.child(
                div()
                    .id(SharedString::from(format!("opt-installed-row-{key}")))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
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
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(name),
                                    )
                                    .when(!info.builtin, |d| d.child(badge("DETECTED", MUTED))),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(c(DIM))
                                    .truncate()
                                    .child(format!("Found in {src} · {phase}")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(if settings.enabled { GOOD } else { DIM }))
                            .child(if settings.enabled { "Optimized" } else { "Off" }),
                    )
                    .child(toggle_btn),
            );
        }
        let summary = if installed.is_empty() {
            String::new()
        } else {
            format!("{on_count} of {} installed games have the optimizer on.", installed.len())
        };
        let mut body = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(h2("Installed games"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when(!installed.is_empty(), |d| {
                                d.child(badge(format!("{} FOUND", installed.len()), GOOD))
                            })
                            .child(scan_btn),
                    ),
            )
            .child(
                div()
                    .mt(px(8.0))
                    .text_size(px(11.5))
                    .text_color(c(MUTED))
                    .line_height(px(17.0))
                    .child(
                        "Noraway reads your Steam and Epic game lists and a few common game folders (names and folders only, read-only), then matches them with the built-in list. Every optimizer switch starts off: when a game starts Noraway asks “Do you want to optimize <game>?” and changes nothing until you press Yes. You can also turn a game's optimizer on here or in the list below. No game file is changed.",
                    ),
            );
        if !summary.is_empty() {
            body = body.child(
                div()
                    .mt(px(6.0))
                    .text_size(px(11.0))
                    .text_color(c(DIM))
                    .child(summary),
            );
        }
        let mut form = div().flex().flex_col().gap(px(8.0));
        form = form
            .child(label("GAME NAME"))
            .child(self.field(cx, Field::ManualName, FieldStyle::Input, "Game name (for example My Game)"))
            .child(label("EXE NAME"))
            .child(self.field(cx, Field::ManualExe, FieldStyle::Input, "Exe file name (for example MyGame.exe)"))
            .child(label("FOLDER (OPTIONAL)"))
            .child(self.field(cx, Field::ManualFolder, FieldStyle::Input, "Install folder (for example C:\\Games\\My Game)"));
        let add_btn = btn_primary("opt-manual-add", "Add game").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            this.add_manual_game(cx);
        }));
        body
            .child(list)
            .child(div().mt(px(12.0)).mb(px(8.0)).child(divider()))
            .child(section("ADD A GAME BY HAND", None))
            .child(
                div()
                    .mt(px(2.0))
                    .mb(px(8.0))
                    .text_size(px(11.0))
                    .text_color(c(MUTED))
                    .line_height(px(16.0))
                    .child("Use this when the scan misses a game. Type a name and the exe file name; the folder is optional but recommended. Noraway then watches for that exe inside that folder, or by exe name only when no folder is set. The game gets a card, a switch and the same optimizer rules as every other game. No game file is touched."),
            )
            .child(form)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(10.5))
                            .text_color(c(DIM))
                            .child("A full exe path also fills the folder. Built-in games are not added twice."),
                    )
                    .child(add_btn),
            )
            .into_any_element()
    }

    fn game_card(
        &mut self,
        cx: &mut Context<Self>,
        game: &GameInfo,
        settings: GameOptimizerSettings,
        status: &OptimizerStatus,
    ) -> AnyElement {
        let label = game.name.clone();
        let key = game.key.clone();
        let id = game.key.clone();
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

    pub fn optimizer_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !self.readiness_loaded {
            self.refresh_readiness(cx);
        }
        if !self.optimizer_scan_asked {
            self.optimizer_scan_asked = true;
            if crate::platform::game_detection_supported() {
                self.runtime.send(Command::ScanGames);
            }
        }
        if self.shared.games.is_empty() || !self.shared.games.iter().any(|g| g.key == self.optimizer_game) {
            self.optimizer_game = self
                .shared
                .games
                .first()
                .map(|g| g.key.clone())
                .unwrap_or_else(|| "fortnite".to_string());
        }
        let mut any_active = false;
        for status in self.shared.optimizer.values() {
            if status.phase == OptimizerPhase::Active {
                any_active = true;
            }
        }

        let running_card = self.running_now_banner(cx);
        let active_card = self.active_now_card(cx);
        let installed_card = self.installed_card(cx);
        let list_card = self.game_list_card(cx);
        let selected_key = self.optimizer_game.clone();
        let selected = self
            .shared
            .games
            .iter()
            .find(|g| g.key == selected_key)
            .cloned()
            .unwrap_or_else(|| GameInfo {
                key: selected_key.clone(),
                name: games::name_for(&selected_key),
                common: false,
                builtin: false,
                manual: false,
                installed: None,
                launch: None,
            });
        let settings = self.state.optimizer_for(&selected.key);
        let status = self.status_for(&selected.key, &selected.name, &settings);
        let detail_card = self.game_card(cx, &selected, settings.clone(), &status);
        let status_card = self.status_card(&status, settings.clone());

        let cards = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .gap(px(16.0))
            .child(running_card)
            .child(active_card)
            .child(installed_card)
            .child(list_card)
            .child(detail_card);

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
                .child(step("Game starts:", "Noraway finds the game process by its exe name (and folder for shared names) within about 0.1 s and shows it at the top of this tab and at the top of the window, with its cover. Then it asks “Do you want to optimize <game>?”. Nothing is changed until you press Yes.", if any_active { GOOD } else { DIM }))
                .child(step("You press Yes:", "the optimizer switches for that game turn on. Noraway raises its priority and does what the other switches ask: suspends the ticked helper apps, trims unused memory once, switches the power plan, and applies the network tweaks. If you already turned that game's switch on, this happens when the game starts.", DIM))
                .child(step("You press No:", "nothing is changed, and Noraway does not ask again for that same game session.", DIM))
                .child(step("Game closes:", "every changed value goes back: CPU, thread, I/O and memory priority, suspended helper apps resume, the old Windows power plan and network values come back, and Noraway's own priority comes back too.", DIM))
                .child(step("Switch goes off:", "changes for that game stop at once and the original values come back. The other games keep their own switches and settings.", DIM))
                .child(step("Restore everything:", "the button at the top of this tab puts every active change back at once (game priority, helper apps, power plan, network values) and pauses the optimizer until the game closes or you change a switch.", DIM))
                .child(step("Every start:", "every optimizer switch starts off when the app starts. Nothing is applied on its own and nothing is applied at start-up.", DIM))
                .child(step("Noraway closes:", "the original values are restored before the app exits and again when the input layer stops.", DIM))
                .child(step("Crash:", "while a boost is active, the per-game values are saved in noraway-state.json and the system changes (suspended helper PIDs, old power plan, old network values) are saved in optimizer-system-backup.json. The next start restores them; a suspended helper is resumed only if the PID still runs the same exe. A helper whose resume Windows refuses stays in the backup and is tried again.", MUTED)),
        );

        // ----- session log card -----
        let mut session_rows = div()
            .flex()
            .flex_col()
            .mt(px(10.0))
            .rounded(px(12.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .overflow_hidden();
        session_rows = session_rows.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(7.0))
                .border_b_1()
                .border_color(c(BORDER_SOFT))
                .child(div().w(px(112.0)).flex_shrink_0().child(label("GAME")))
                .child(div().w(px(76.0)).child(label("IN GAME")))
                .child(div().w(px(76.0)).child(label("OPTIMIZER")))
                .child(div().w(px(48.0)).child(label("BOOSTS")))
                .child(div().w(px(66.0)).child(label("PEAK/s")))
                .child(div().flex_1().min_w(px(0.0)).child(label("POWER PLAN"))),
        );
        if self.state.session_log.is_empty() {
            session_rows = session_rows.child(
                div()
                    .px(px(10.0))
                    .py(px(9.0))
                    .text_size(px(11.5))
                    .text_color(c(DIM))
                    .child("No game time logged yet. Start a supported game while Noraway runs."),
            );
        }
        for entry in &self.state.session_log {
            let plan = if entry.power_plan.is_empty() { "—".to_string() } else { entry.power_plan.clone() };
            let name = if entry.name.is_empty() {
                games::name_for(&entry.game)
            } else {
                entry.name.clone()
            };
            session_rows = session_rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .py(px(7.0))
                    .border_b_1()
                    .border_color(c(BORDER_SOFT))
                    .child(div().w(px(112.0)).flex_shrink_0().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).truncate().child(name))
                    .child(div().w(px(76.0)).text_size(px(12.0)).child(noraway_core::session::format_duration(entry.seconds)))
                    .child(div().w(px(76.0)).text_size(px(12.0)).text_color(c(MUTED)).child(noraway_core::session::format_duration(entry.boost_seconds)))
                    .child(div().w(px(48.0)).text_size(px(12.0)).text_color(c(MUTED)).child(entry.boosts.to_string()))
                    .child(div().w(px(66.0)).text_size(px(12.0)).text_color(c(MUTED)).child(format_rate(entry.peak_rate)))
                    .child(div().flex_1().min_w(px(0.0)).text_size(px(12.0)).text_color(c(MUTED)).truncate().child(plan)),
            );
        }
        let session_note = if crate::platform::game_detection_supported() {
            "Time is counted while Noraway runs and sees the game process. Boosts counts how often the optimizer became active for that game. Peak/s is the highest mouse + keyboard input rate seen while the game ran. Saved every few seconds and on exit; Reset clears all rows."
        } else {
            "Game detection is Windows only, so these rows stay empty here. On Windows Noraway counts the time it sees each game process while it runs."
        };
        let session_card = card()
            .mt(px(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Session log"))
                    .child(
                        btn_small("session-reset", "Reset session log", true).on_click(
                            cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| this.reset_session_log(cx)),
                        ),
                    ),
            )
            .child(session_rows)
            .child(div().mt(px(8.0)).text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(session_note));

        // ----- PC readiness check (read-only) -----
        let readiness_card: AnyElement = if self.readiness_supported {
            let mut ready_rows = div().flex().flex_col().gap(px(7.0));
            for row in &self.readiness {
                let tone = match row.tone {
                    ReadinessTone::Good => GOOD,
                    ReadinessTone::Warn => WARN,
                    ReadinessTone::Info => MUTED,
                    ReadinessTone::Unknown => DIM,
                };
                ready_rows = ready_rows.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .p(px(10.0))
                        .rounded(px(10.0))
                        .bg(c(INSET))
                        .border_1()
                        .border_color(c(BORDER_SOFT))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(row.name.clone()))
                                .child(badge(row.value.clone(), tone)),
                        )
                        .child(div().text_size(px(11.0)).text_color(c(MUTED)).line_height(px(16.0)).child(row.hint.clone()))
                        .child(div().text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(format!("To change it yourself: {}", row.fix))),
                );
            }
            card()
                .mt(px(16.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(h2("PC readiness check"))
                        .child(
                            btn_small("readiness-check", "Check again", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                this.refresh_readiness(cx);
                                this.toast(cx, "PC readiness checked again. Nothing was changed.");
                            })),
                        ),
                )
                .child(div().mt(px(6.0)).text_size(px(11.5)).text_color(c(MUTED)).child("Read-only: Noraway reads these Windows settings and changes nothing. Change them yourself if you want to."))
                .child(div().mt(px(10.0)).child(ready_rows))
                .into_any_element()
        } else {
            card()
                .mt(px(16.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(h2("PC readiness check"))
                        .child(badge("WINDOWS ONLY", WARN)),
                )
                .child(div().mt(px(10.0)).child(note_box("The PC readiness check reads Windows settings only. Nothing here was read or changed on this system.", MUTED)))
                .into_any_element()
        };

        let right_column = div()
            .flex()
            .flex_col()
            .w(px(520.0))
            .flex_shrink_0()
            .child(status_card)
            .child(session_card)
            .child(readiness_card)
            .child(tips_card)
            .child(steps_card);
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .w_full()
            .min_w(px(0.0))
            .child(cards)
            .child(right_column)
            .into_any_element()
    }
}
