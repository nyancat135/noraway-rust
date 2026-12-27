//! Optimizer screen layout: the cards on the left and the status, session
//! log, readiness check and tips on the right. Split out of
//! `optimizer_screen.rs`; same `NorawayApp` impl.

use gpui::prelude::*;
use gpui::*;
use noraway_core::format::format_rate;
use noraway_core::games;
use noraway_core::optimizer::phase_label;
use noraway_core::readiness::ReadinessTone;
use noraway_core::types::*;

use crate::runtime::Command;
use super::ROCKET_LEAGUE_TIPS;
use super::super::theme::*;
use super::super::widgets::*;
use super::super::NorawayApp;

impl NorawayApp {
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

        // First draw with installed or hand-added games: start on the first
        // game in the cover library when the default selection is not in it.
        let grid_games = self.cover_grid_games();
        if !self.cover_grid_auto_done()
            && !grid_games.is_empty()
            && !grid_games.iter().any(|g| g.key == self.optimizer_game)
        {
            self.cover_grid_mark_auto();
            self.optimizer_game = grid_games[0].key.clone();
        }
        let cover_library = self.cover_library_card(cx);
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
                launcher: None,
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
            .w(relative(0.38))
            .min_w(px(500.0))
            .max_w(px(760.0))
            .flex_shrink_0()
            .child(status_card)
            .child(session_card)
            .child(readiness_card)
            .child(tips_card)
            .child(steps_card);
        let columns = div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .w_full()
            .min_w(px(0.0))
            .child(cards)
            .child(right_column);
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.0))
            .gap(px(16.0))
            .child(cover_library)
            .child(columns)
            .into_any_element()
    }
}
