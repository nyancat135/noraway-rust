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

}

#[path = "optimizer_screen_cards.rs"]
mod optimizer_screen_cards;
#[path = "optimizer_screen_view.rs"]
mod optimizer_screen_view;
