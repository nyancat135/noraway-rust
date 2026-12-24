//! Optimizer screen: installed-game scan, the full game list (common games
//! first), the selected game's card, live status, session log, PC readiness
//! check and tips.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::format_rate;
use noraway_core::games;
use noraway_core::optimizer::{empty_optimizer_status, io_label, mem_label, phase_label};
use noraway_core::readiness::ReadinessTone;
use noraway_core::types::*;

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
    fn update_optimizer(&mut self, cx: &mut Context<Self>, game: &str, f: impl FnOnce(&mut GameOptimizerSettings)) {
        let key = game.to_string();
        self.edit(cx, |s| {
            let mut g = s.optimizer_for(&key);
            f(&mut g);
            s.set_optimizer_for(&key, g);
        });
        let updated = self.state.optimizer_for(game);
        self.runtime.send(Command::SetOptimizer(game.to_string(), updated));
    }

    fn status_for(&self, key: &str, name: &str, settings: &GameOptimizerSettings) -> OptimizerStatus {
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
                        format!("{toggle_name} optimizer is on. Noraway watches for {toggle_name} now.")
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
            format!("{on_count} of {} installed games are optimized.", installed.len())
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
                        "Noraway reads your Steam and Epic game lists and a few common game folders (names and folders only, read-only), then matches them with the built-in list. Every game is optimized by default; turn any game off here or in the list below. No game file is changed.",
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

    fn game_row(&self, cx: &mut Context<Self>, info: &GameInfo, selected_key: &str) -> AnyElement {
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
        let sub = if !settings.enabled {
            "Off".to_string()
        } else if status.active {
            "Active now".to_string()
        } else if let Some(src) = &info.installed {
            format!("Installed · {src}")
        } else if info.manual {
            "Added by hand".to_string()
        } else {
            "Not found on this PC".to_string()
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
    fn game_list_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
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
                        "Select a game to see its switches and live status. Every game is optimized while it runs unless you turn it off. Noraway finds a running game by its exe name (and folder for shared names); it never opens game files.",
                    ),
            );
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
        card_el.into_any_element()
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
            "While {label} runs, Noraway raises the priority of the {label} game process so Windows gives it CPU time first, and lowers its own priority so it takes no CPU from the game. It can also switch the Windows power plan to High performance and put the old plan back after. Noraway finds the game by process name (and folder for shared names) only. It puts every value back when the game closes, when the switch goes off, or when Noraway closes."
        );

        let toggle_key = key.clone();
        let toggle_label = label.clone();
        let enabled_toggle = toggle(
            format!("opt-enable-{id}"),
            format!("Optimize while {label} runs"),
            Some(format!("Automatic: starts when {label} starts, stops when {label} closes.").into()),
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
                    format!("{label} optimizer is on. Noraway watches for {label} now.")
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
            "Only process priority, Noraway's own priority and (if enabled) the Windows power plan change. No {label} files, config or registry are touched."
        );
        let safety_note = format!(
            "No game files touched. Noraway reads only the game's folder name and exe name to find the running process; it does not edit, delete, move or add any file in the {label} folder, changes no {label} config or registry key, and does not inject code, hook the game, or read or write game memory. The power plan switch only selects a built-in Windows power plan and puts your old plan back after."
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
        let toggles = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(io_toggle)
            .child(lower_toggle)
            .child(power_toggle);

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
                .child(step("Game starts:", "Noraway finds the game process by its exe name (and folder for shared names) within about 0.1 s and raises its priority. It also switches the power plan if that switch is on. A small status appears here and on the chip.", if any_active { GOOD } else { DIM }))
                .child(step("Game closes:", "every changed value goes back to the original CPU, thread, I/O and memory priority, the old Windows power plan comes back, and Noraway's own priority comes back too.", DIM))
                .child(step("Switch goes off:", "changes for that game stop at once and the original values come back. The other games keep their own switches and settings.", DIM))
                .child(step("Noraway closes:", "the original values are restored before the app exits and again when the input layer stops.", DIM))
                .child(step("Crash:", "while a boost is active, the original values (and the old power plan) are saved in noraway-state.json. The next start checks the process name and restores them if the game is still running; a saved power plan is always put back.", MUTED)),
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
