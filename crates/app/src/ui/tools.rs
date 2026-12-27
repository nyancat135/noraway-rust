//! Tools screen: quick game launch, a system performance snapshot, play time
//! with a break reminder, a hotkey cheat sheet and an aim (eDPI / cm/360)
//! converter. Everything is local: no account, no network, no telemetry, and
//! no game file or anti-cheat process is touched.

use gpui::prelude::*;
use gpui::*;
use noraway_core::session::{GameSession, format_duration};
use noraway_core::tools::{
    AIM_GAMES, AIM_SENS_MAX, AIM_SENS_MIN, BREAK_CHOICES, aim_game, cm_per_360, edpi, format_clock,
    format_edpi, format_mem, format_sens, format_uptime, sens_for_cm360,
};
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::{Field, FieldStyle, NorawayApp};
use crate::runtime::Command;

/// Answer from the launch worker thread for one Quick launch click.
pub struct LaunchOutcome {
    pub key: String,
    pub game: String,
    /// Store name (for example "Steam") when a store link was used.
    pub via: Option<&'static str>,
    pub result: Result<(), String>,
}

/// Quick launch state: the game that is starting now and the worker's answer.
pub struct LaunchUi {
    pub starting: Option<String>,
    rx: Option<std::sync::mpsc::Receiver<LaunchOutcome>>,
}

impl LaunchUi {
    pub fn new() -> Self {
        Self { starting: None, rx: None }
    }
}

/// Small stat tile: uppercase caption, big value and a quiet sub line.
fn tile(cap: &'static str, value: impl Into<SharedString>, sub: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .flex_1()
        .min_w(px(0.0))
        .p(px(11.0))
        .rounded(px(12.0))
        .bg(c(INSET))
        .border_1()
        .border_color(c(BORDER_SOFT))
        .child(label(cap))
        .child(div().text_size(px(18.0)).font_weight(FontWeight::BOLD).truncate().child(value.into()))
        .child(div().text_size(px(10.5)).text_color(c(DIM)).line_height(px(14.0)).child(sub.into()))
}

fn keys(list: &[&str]) -> Vec<String> {
    list.iter().map(|k| k.to_string()).collect()
}

/// Total logged game time across every game in the session log.
fn total_seconds(log: &[GameSession]) -> f64 {
    log.iter()
        .filter(|s| !s.game.is_empty() && s.seconds.is_finite() && s.seconds > 0.0)
        .map(|s| s.seconds)
        .sum()
}

/// Name and seconds of the game with the most logged time (first on a tie).
fn top_game(log: &[GameSession]) -> Option<(String, f64)> {
    let mut best: Option<(String, f64)> = None;
    for s in log {
        if !(s.seconds.is_finite() && s.seconds > 0.0) || s.game.is_empty() {
            continue;
        }
        if best.as_ref().map(|(_, b)| s.seconds > *b).unwrap_or(true) {
            let name = if s.name.trim().is_empty() {
                noraway_core::games::name_for(&s.game)
            } else {
                s.name.clone()
            };
            best = Some((name, s.seconds));
        }
    }
    best
}

impl NorawayApp {
    /// Display name of a game key from the live game list.
    pub fn game_name(&self, key: &str) -> String {
        self.shared
            .games
            .iter()
            .find(|g| g.key == key)
            .map(|g| g.name.clone())
            .unwrap_or_else(|| noraway_core::games::name_for(key))
    }

    /// Start a game from the Quick launch card through the store that owns it
    /// (or from its exe when it was added by hand). Work runs on a worker
    /// thread: a Win32 shell or process call on the window thread can pump the
    /// message loop and re-enter the app while the UI is borrowed. The answer
    /// is read in `poll_launch` on the normal poll loop.
    pub fn launch_game(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(game) = self.shared.games.iter().find(|g| g.key == key).cloned() else {
            self.toast(cx, "That game is no longer in the list.");
            return;
        };
        if self.launch_ui.starting.is_some() {
            self.toast(cx, "Another game is starting. Wait a moment, then try again.");
            return;
        }
        self.launch_ui.starting = Some(key.to_string());
        let (tx, rx) = std::sync::mpsc::channel::<LaunchOutcome>();
        let worker_game = game.clone();
        let worker_key = game.key.clone();
        let spawned = std::thread::Builder::new()
            .name("noraway-launch".to_string())
            .spawn(move || {
                let outcome = match crate::launcher::launch(&worker_game) {
                    Ok(via) => LaunchOutcome {
                        key: worker_key,
                        game: worker_game.name.clone(),
                        via,
                        result: Ok(()),
                    },
                    Err(msg) => LaunchOutcome {
                        key: worker_key,
                        game: worker_game.name.clone(),
                        via: None,
                        result: Err(msg),
                    },
                };
                let _ = tx.send(outcome);
            });
        match spawned {
            Ok(_) => {
                self.launch_ui.rx = Some(rx);
                cx.notify();
            }
            Err(e) => {
                self.launch_ui.starting = None;
                self.toast(cx, format!("Could not start {}: {e}.", game.name));
                cx.notify();
            }
        }
    }

    /// Read the answer from the launch worker thread and show it in the toast.
    pub fn poll_launch(&mut self, cx: &mut Context<Self>) {
        let outcome = match self.launch_ui.rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(outcome)) => Some(outcome),
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => Some(LaunchOutcome {
                key: String::new(),
                game: String::new(),
                via: None,
                result: Err("The game launcher did not answer. Try again.".to_string()),
            }),
            _ => None,
        };
        let Some(outcome) = outcome else { return };
        self.launch_ui.starting = None;
        self.launch_ui.rx = None;
        match outcome.result {
            Ok(()) => {
                let optimizer_line = if !crate::platform::game_detection_supported() {
                    String::new()
                } else if self.state.optimizer_for(&outcome.key).enabled {
                    " The optimizer starts when the game is detected.".to_string()
                } else {
                    " The optimizer is off for this game.".to_string()
                };
                let text = match outcome.via {
                    Some(store) => format!("{} is starting through {store}.{optimizer_line}", outcome.game),
                    None => format!("{} is starting.{optimizer_line}", outcome.game),
                };
                self.toast(cx, text);
            }
            Err(msg) => self.toast(cx, msg),
        }
        cx.notify();
    }

    pub fn tools_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.0))
            .child(page_head(
                "GAME TOOLS",
                "Tools",
                "Small local tools that help while you play: start a game, watch your system, track play time, convert your aim and check the hotkeys. No account, no network and no telemetry.",
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(16.0))
                    .w_full()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(16.0))
                            .child(self.quick_launch_card(cx))
                            .child(self.playtime_card(cx))
                            .child(self.hotkeys_card(cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w(relative(0.36))
                            .min_w(px(460.0))
                            .max_w(px(700.0))
                            .flex_shrink_0()
                            .gap(px(16.0))
                            .child(self.performance_card())
                            .child(self.aim_card(cx)),
                    ),
            )
            .into_any_element()
    }

    // ---------- quick launch ----------

    fn quick_launch_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let supported = crate::platform::game_detection_supported();
        let games: Vec<GameInfo> = self
            .shared
            .games
            .iter()
            .filter(|g| g.launcher.is_some() || g.launch.is_some())
            .cloned()
            .collect();
        let running = self.shared.running_games.clone();
        let mut list = div().flex().flex_col().gap(px(7.0)).mt(px(12.0)).w_full();
        for game in &games {
            let key = game.key.clone();
            let is_running = running.contains(&game.key);
            let starting = self.launch_ui.starting.as_deref() == Some(game.key.as_str());
            let optimizer_on = self.state.optimizer_for(&game.key).enabled;
            let store_badge = match &game.launcher {
                Some(l) => l.kind.badge().to_string(),
                None if game.manual => "BY HAND".to_string(),
                None => "EXE".to_string(),
            };
            let folder = game
                .launcher
                .as_ref()
                .map(|l| l.folder.trim())
                .filter(|f| !f.is_empty())
                .map(|f| f.to_string())
                .or_else(|| {
                    game.launch
                        .as_deref()
                        .and_then(|p| std::path::Path::new(p).parent())
                        .map(|p| p.display().to_string())
                })
                .unwrap_or_default();
            let action: AnyElement = if is_running {
                badge("RUNNING", GOOD).into_any_element()
            } else if starting {
                badge("STARTING", WARN).into_any_element()
            } else {
                btn_small(format!("launch-{}", game.key), "Launch", false)
                    .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        this.launch_game(&key, cx);
                    }))
                    .into_any_element()
            };
            let top_row = div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(dot(if is_running { GOOD } else if optimizer_on { MUTED } else { DIM }, 7.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(game.name.clone()),
                                )
                                .child(badge(store_badge, MUTED)),
                        )
                        .child(div().text_size(px(10.5)).text_color(c(DIM)).truncate().child(folder)),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(if optimizer_on { GOOD } else { DIM }))
                        .whitespace_nowrap()
                        .child(if optimizer_on { "Optimizer on" } else { "Optimizer off" }),
                )
                .child(action);
            // Pick the profile this game loads when it opens (or the Default profile).
            let picker = self.profile_picker(cx, &game.key, &game.name);
            list = list.child(
                div()
                    .id(SharedString::from(format!("launch-row-{}", game.key)))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .child(top_row)
                    .child(picker),
            );
        }
        let count_badge = badge(
            if games.is_empty() { "NO GAMES YET".to_string() } else { format!("{} READY", games.len()) },
            if games.is_empty() { DIM } else { GOOD },
        );
        let scan = btn_small("tools-scan", "Scan again", true).on_click(cx.listener(
            |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.runtime.send(Command::ScanGames);
                this.toast(cx, "Scanning your installed games. Noraway reads game lists and folder names only and changes nothing.");
            },
        ));
        let body: AnyElement = if games.is_empty() {
            note_box(
                if supported {
                    "No game with a known store link or exe file yet. Press Scan again: Noraway reads your Steam, Epic Games, GOG, EA and Ubisoft game lists and a few common game folders (names, folders and store ids only, read-only). A game added by hand on the Optimizer tab is listed here too when its folder and exe are right."
                } else {
                    "The installed-game scan is in the Windows build only, so no games were found here. A game added by hand on the Optimizer tab is listed here when its folder and exe exist on this system."
                },
                MUTED,
            )
            .mt(px(12.0))
            .into_any_element()
        } else {
            list.into_any_element()
        };
        card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(h2("Quick launch"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(count_badge)
                            .when(supported, |d| d.child(scan)),
                    ),
            )
            .child(div().mt(px(8.0)).child(muted(
                "Start a game with one click. Pick the profile the game loads in its row (or let it follow the Default profile). On Windows, Noraway sees the game start and loads that profile by itself. The optimizer still asks first.",
            )))
            .child(body)
            .child(div().mt(px(10.0)).text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(
                "Launch starts each game through the store that owns it (Steam, Epic Games, GOG, EA or Ubisoft) with the store's own link, so the store starts the game and opens by itself when it is closed. A game added by hand starts from its own exe file. Noraway changes no game file and never touches anti-cheat.",
            ))
            .into_any_element()
    }

    // ---------- system snapshot ----------

    fn performance_card(&self) -> AnyElement {
        let s = self.sys_snapshot.clone();
        let cores = if s.cpu_cores > 0 {
            format!("{} logical cores", s.cpu_cores)
        } else {
            "cores not read".to_string()
        };
        let cpu = s
            .cpu_percent
            .map(|v| format!("{}%", v.round() as i32))
            .unwrap_or_else(|| "—".to_string());
        let (mem_value, mem_sub) = if s.mem_total_mb > 0 {
            let pct = (s.mem_used_mb as f64 * 100.0 / s.mem_total_mb as f64).round() as i32;
            (
                format_mem(s.mem_used_mb),
                format!("of {} · {}% in use", format_mem(s.mem_total_mb), pct),
            )
        } else {
            ("—".to_string(), "memory not read".to_string())
        };
        let own = if s.own_mem_mb > 0 { format_mem(s.own_mem_mb) } else { "—".to_string() };
        let uptime = if s.uptime_secs > 0 { format_uptime(s.uptime_secs) } else { "—".to_string() };
        card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("System snapshot"))
                    .child(badge("LIVE", GOOD)),
            )
            .child(div().mt(px(12.0)).flex().flex_row().gap(px(8.0))
                .child(tile("CPU LOAD", cpu, cores))
                .child(tile("MEMORY USED", mem_value, mem_sub)))
            .child(div().mt(px(8.0)).flex().flex_row().gap(px(8.0))
                .child(tile("NORAWAY MEMORY", own, "this app's working set"))
                .child(tile("PC UPTIME", uptime, "since the system started")))
            .child(div().mt(px(10.0)).text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(
                "Read about once a second from the system CPU, memory and uptime counters. Read-only: it changes nothing, reads no game data and sends nothing.",
            ))
            .into_any_element()
    }

    // ---------- play time and break reminder ----------

    fn playtime_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let supported = crate::platform::game_detection_supported();
        let live = !self.shared.running_games.is_empty() && self.state.started;
        let names: Vec<String> = if live {
            self.shared.running_games.iter().map(|k| self.game_name(k)).collect()
        } else {
            Vec::new()
        };
        let (clock_cap, clock_value, clock_sub) = if live {
            ("IN GAME NOW", format_clock(self.play_session_seconds), names.join(" · "))
        } else if self.last_session_seconds > 0.0 {
            (
                "LAST SESSION",
                format_clock(self.last_session_seconds),
                if self.last_session_games.is_empty() {
                    "Game closed".to_string()
                } else {
                    self.last_session_games.join(" · ")
                },
            )
        } else {
            (
                "IN GAME NOW",
                format_clock(0.0),
                if supported {
                    "No tracked game is running.".to_string()
                } else {
                    "Game detection is in the Windows build only.".to_string()
                },
            )
        };

        let today = format_duration(self.state.tools.playtime.today_seconds);
        let logged = format_duration(total_seconds(&self.state.session_log));
        let (top_name, top_sub) = match top_game(&self.state.session_log) {
            Some((name, secs)) => (name, format_duration(secs)),
            None => ("—".to_string(), "no game time logged yet".to_string()),
        };

        let minutes = self.state.tools.playtime.break_minutes;
        let mut choices = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0));
        for choice in BREAK_CHOICES {
            let active = minutes == choice;
            choices = choices.child(
                btn_small(
                    format!("tool-break-{choice}"),
                    if choice == 0 { "Off".to_string() } else { format!("{choice} min") },
                    !active,
                )
                .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.play_since_break = 0.0;
                    this.edit(cx, |s| s.tools.playtime.break_minutes = choice);
                    this.toast(
                        cx,
                        if choice == 0 {
                            "Break reminder is off.".to_string()
                        } else {
                            format!("Break reminder: every {choice} minutes of play.")
                        },
                    );
                })),
            );
        }
        let (break_text, break_reset): (String, AnyElement) = if minutes == 0 {
            ("Off. Pick a time to get a quiet reminder to stand up and stretch while you play.".to_string(), div().into_any_element())
        } else {
            let remaining = (minutes as f64 * 60.0 - self.play_since_break).max(0.0);
            (
                format!(
                    "Next reminder in {}. A short message shows in Noraway after every {} minutes of play.",
                    format_duration(remaining),
                    minutes
                ),
                btn_small("tool-break-reset", "Reset break timer", true)
                    .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        this.play_since_break = 0.0;
                        this.toast(cx, "Break timer reset.");
                        cx.notify();
                    }))
                    .into_any_element(),
            )
        };

        card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Play time"))
                    .child(badge(if live { "IN GAME" } else { "IDLE" }, if live { GOOD } else { DIM })),
            )
            .child(
                div()
                    .mt(px(12.0))
                    .p(px(14.0))
                    .rounded(px(12.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .child(label(clock_cap))
                    .child(div().text_size(px(34.0)).font_weight(FontWeight::BOLD).line_height(px(38.0)).child(clock_value))
                    .child(div().text_size(px(11.5)).text_color(c(MUTED)).child(clock_sub)),
            )
            .child(div().mt(px(10.0)).flex().flex_row().gap(px(8.0))
                .child(tile("TODAY", today, "resets at midnight"))
                .child(tile("LOGGED TOTAL", logged, "all games in the session log"))
                .child(tile("TOP GAME", top_name, top_sub)))
            .child(section("BREAK REMINDER", None))
            .child(choices)
            .child(
                div()
                    .mt(px(8.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(div().flex_1().min_w(px(0.0)).text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(break_text))
                    .child(break_reset),
            )
            .child(div().mt(px(10.0)).text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(
                if supported {
                    "Counts time while Noraway runs and sees a tracked game. Today's time resets at midnight; the logged total is the session log on the Optimizer tab. The break reminder is a message in Noraway only and changes nothing in the game."
                } else {
                    "Game detection is in the Windows build only, so these counters stay at zero here. On Windows Noraway counts the time it sees a tracked game process while it runs."
                },
            ))
            .into_any_element()
    }

    // ---------- hotkey cheat sheet ----------

    fn hotkeys_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let overlay_key = self.state.crosshair.overlay_hotkey.trim().to_string();
        let overlay_keys = if overlay_key.is_empty() { keys(&["Off"]) } else { vec![overlay_key.clone()] };
        let mut key_row = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0));
        key_row = key_row.child(
            btn_small("tools-key-off", "Off", !overlay_key.is_empty()).on_click(cx.listener(
                |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.edit(cx, |s| s.crosshair.overlay_hotkey.clear());
                    this.toast(cx, "Crosshair toggle key is off. Use the switch on the Crosshair tab to show or hide the crosshair.");
                },
            )),
        );
        for key in noraway_core::keymap::OVERLAY_KEY_CHOICES {
            let active = overlay_key == *key;
            let key_owned = key.to_string();
            key_row = key_row.child(
                btn_small(format!("tools-key-{key}"), *key, !active).on_click(cx.listener(
                    move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let key_owned = key_owned.clone();
                        this.edit(cx, |s| s.crosshair.overlay_hotkey = key_owned.clone());
                        this.toast(cx, format!("{key_owned} hides and shows the crosshair overlay in any window."));
                    },
                )),
            );
        }
        let key_line = if overlay_key.is_empty() {
            "No toggle key. Pick one to hide or show the crosshair without leaving the game. The switch on the Crosshair tab still works.".to_string()
        } else {
            format!("Press {overlay_key} in any window to hide or show the crosshair, also while a game has focus. It flips the same switch as the Crosshair tab, so the preview, the overlay and the saved setting stay together. Default: F8.")
        };
        let key_box = div()
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(label("CROSSHAIR SHOW / HIDE KEY"))
            .child(key_row)
            .child(div().text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(key_line));
        let row = |action: &'static str, combo: Vec<String>, note: &'static str| -> AnyElement {
            let mut chips = div().flex().items_center().gap(px(4.0)).flex_shrink_0();
            for (i, k) in combo.iter().enumerate() {
                if i > 0 {
                    chips = chips.child(div().text_size(px(10.5)).text_color(c(DIM)).child("+"));
                }
                chips = chips.child(chip(k.clone()));
            }
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .py(px(8.0))
                .border_b_1()
                .border_color(c(BORDER_SOFT))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .flex_1()
                        .min_w(px(0.0))
                        .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(action))
                        .child(div().text_size(px(11.0)).text_color(c(DIM)).child(note)),
                )
                .child(chips)
                .into_any_element()
        };
        let rows = div()
            .flex()
            .flex_col()
            .mt(px(10.0))
            .child(row(
                "Show or hide the crosshair overlay",
                overlay_keys,
                "Noraway key. Change it above or on the Crosshair screen (F1–F9, F11, F12 or Off).",
            ))
            .child(row("Open Game Bar", keys(&["Win", "G"]), "Windows Game Bar (on by default in Windows 10 and 11)."))
            .child(row("Take a screenshot (Game Bar)", keys(&["Win", "Alt", "PrtScn"]), "Windows saves it in Videos → Captures."))
            .child(row("Start or stop a recording (Game Bar)", keys(&["Win", "Alt", "R"]), "Windows Game Bar recording."))
            .child(row("Record the last 30 seconds (Game Bar)", keys(&["Win", "Alt", "G"]), "Needs background recording on in Game Bar settings."))
            .child(row("Fullscreen on or off in most games", keys(&["Alt", "Enter"]), "The game must allow it."))
            .child(row("Switch between open apps", keys(&["Alt", "Tab"]), "Windows."));
        card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Hotkey cheat sheet"))
                    .child(badge("REFERENCE", MUTED)),
            )
            .child(div().mt(px(10.0)).child(key_box))
            .child(rows)
            .child(div().mt(px(10.0)).text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(
                if cfg!(windows) {
                    "The Game Bar keys work when Game Bar is on (Windows Settings → Gaming → Game Bar). This card is a reference only: Noraway changes nothing and sends no keys to other apps."
                } else {
                    "The Game Bar and Windows keys are for the Windows app. This card is a reference only: Noraway changes nothing and sends no keys to other apps."
                },
            ))
            .into_any_element()
    }

    // ---------- aim converter ----------

    fn aim_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let game = aim_game(&self.state.tools.aim_game);
        let dpi = self.state.tools.aim_dpi;
        let sens = self.state.tools.aim_sens;

        let mut game_row = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0));
        for g in AIM_GAMES {
            let active = g.key == game.key;
            game_row = game_row.child(
                btn_small(format!("aim-game-{}", g.key), g.name, !active).on_click(cx.listener(
                    move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        this.edit(cx, |s| s.tools.aim_game = g.key.to_string());
                    },
                )),
            );
        }

        let dpi_field = self.field(cx, Field::AimDpi, FieldStyle::Input, "800");
        let sens_field = self.field(
            cx,
            Field::AimSens,
            FieldStyle::Input,
            if game.percent { "6.5" } else { "1.0" },
        );
        let fields = div()
            .flex()
            .flex_row()
            .gap(px(10.0))
            .mt(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(label("MOUSE DPI"))
                    .child(dpi_field),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(label(if game.percent { "X-AXIS SENSITIVITY (%)" } else { "IN-GAME SENSITIVITY" }))
                    .child(sens_field),
            );

        let ed = edpi(dpi, sens);
        let cm = cm_per_360(dpi, sens, game.yaw);
        let ed_value = ed.map(format_edpi).unwrap_or_else(|| "—".to_string());
        let cm_value = cm.map(|v| format!("{v:.2} cm")).unwrap_or_else(|| "—".to_string());
        let in_value = cm.map(|v| format!("{:.2} in", v / 2.54)).unwrap_or_else(|| "—".to_string());
        let results = div()
            .flex()
            .flex_row()
            .gap(px(8.0))
            .mt(px(10.0))
            .child(tile("eDPI", ed_value, "DPI × sensitivity"))
            .child(tile("CM / 360", cm_value, "mouse travel per full turn"))
            .child(tile("IN / 360", in_value, "inches per full turn"));

        let mut others = div()
            .flex()
            .flex_col()
            .mt(px(12.0))
            .rounded(px(12.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .overflow_hidden();
        others = others.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(11.0))
                .py(px(7.0))
                .border_b_1()
                .border_color(c(BORDER_SOFT))
                .child(label("SAME FEEL IN OTHER GAMES"))
                .child(div().text_size(px(10.5)).text_color(c(DIM)).child("sensitivity")),
        );
        if let Some(cm) = cm {
            for g in AIM_GAMES {
                if g.key == game.key {
                    continue;
                }
                let value = sens_for_cm360(cm, dpi, g.yaw)
                    .map(|v| format_sens(v, g.percent))
                    .unwrap_or_else(|| "—".to_string());
                others = others.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(11.0))
                        .py(px(6.0))
                        .border_b_1()
                        .border_color(c(BORDER_SOFT))
                        .child(div().text_size(px(12.0)).child(g.name))
                        .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(value)),
                );
            }
        } else {
            others = others.child(
                div()
                    .px(px(11.0))
                    .py(px(9.0))
                    .text_size(px(11.5))
                    .text_color(c(DIM))
                    .child("Type a DPI from 100 to 32000 and a sensitivity from 0.01 to 100 to see the conversion."),
            );
        }

        card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Aim converter"))
                    .child(badge("eDPI · cm/360", ACCENT)),
            )
            .child(div().mt(px(8.0)).child(muted(
                "Find the same mouse feel in another game. Pick the game you play, then type your mouse DPI and your in-game sensitivity.",
            )))
            .child(div().mt(px(10.0)).child(game_row))
            .child(fields)
            .child(results)
            .child(others)
            .child(div().mt(px(10.0)).text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(format!(
                "eDPI is DPI times in-game sensitivity. cm/360 is the mouse travel for one full turn: 360 ÷ (DPI × sensitivity × yaw) × 2.54. Yaw is the degrees per count at sensitivity 1: Counter-Strike 2 and Apex Legends 0.022, Valorant 0.07, Overwatch 2 and Call of Duty 0.0066, Fortnite 0.005555 (X-axis percent, {dpi} DPI now; limit {}). Check the result in game: aim-down-sights multipliers and acceleration are not part of this sum.",
                {
                    let min = (AIM_SENS_MIN * 100.0).round() / 100.0;
                    let max = AIM_SENS_MAX;
                    format!("{min} to {max}")
                }
            )))
            .into_any_element()
    }
}
