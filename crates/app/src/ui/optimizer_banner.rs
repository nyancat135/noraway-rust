//! Cover banner card for the Optimizer screen: the selected game as a tall
//! cover (or a clean title tile), the game title and what the optimizer is
//! doing for it now: Off, Boosting, Restored, Watching, Needs admin, Error.
//! The same module holds the "Running right now" card at the top of the tab
//! and the ask prompt shown at the top of the window when a game starts.
//! Kept in a separate file so the screen file stays readable.

use gpui::prelude::*;
use gpui::*;
use noraway_core::games;
use noraway_core::types::*;

use super::super::super::theme::*;
use super::super::super::widgets::*;
use super::super::super::NorawayApp;

impl NorawayApp {
    /// The selected game as a cover banner card: tall cover art (or a clean
    /// title tile), the game title and what the optimizer is doing for it
    /// now: Off, Boosting, Restored, Watching, or a warning.
    pub(super) fn game_banner(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let selected_key = self.optimizer_game.clone();
        let game = self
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
        let settings = self.state.optimizer_for(&game.key);
        let status = self.status_for(&game.key, &game.name, &settings);
        self.game_banner_for(cx, &game, &settings, &status)
    }

    fn game_banner_for(
        &mut self,
        cx: &mut Context<Self>,
        game: &GameInfo,
        settings: &GameOptimizerSettings,
        status: &OptimizerStatus,
    ) -> AnyElement {
        let state_key = game.key.clone();
        let cover_state = self.cover_for(cx, game, &state_key);
        let name = game.name.clone();
        // "Restored": this game was boosting on an earlier draw, its switch is
        // still on, and the boost has ended since (game closed or restored).
        let restored = crate::cover_art::note_optimizer(
            &game.key,
            settings.enabled,
            status.active,
            status.admin_required || status.phase == OptimizerPhase::Error,
        );

        let (state_word, state_tone, state_line) = if !settings.enabled {
            (
                "OFF",
                DIM,
                format!("Optimizer is off for {name}. When {name} starts, Noraway asks before it changes anything."),
            )
        } else if status.admin_required {
            (
                "NEEDS ADMIN",
                WARN,
                "Windows needs administrator rights for this game. Right-click Noraway and choose “Run as administrator”."
                    .to_string(),
            )
        } else if status.phase == OptimizerPhase::Error {
            (
                "ERROR",
                WARN,
                "Windows refused the last change. Noraway keeps watching and tries again every 5 seconds."
                    .to_string(),
            )
        } else if status.active {
            (
                "BOOSTING",
                GOOD,
                format!("{name} is running and its optimizer changes are on now."),
            )
        } else if restored {
            (
                "RESTORED",
                ACCENT,
                format!(
                    "{name} closed and every optimizer change was put back. The banner is ready for the next run."
                ),
            )
        } else {
            (
                "WATCHING",
                MUTED,
                format!("The switch is on. Noraway optimizes {name} while it runs and puts every value back when it closes."),
            )
        };

        let source = if self.state.manual_games.iter().any(|m| m.key == game.key) {
            "Added by hand on this tab".to_string()
        } else if let Some(src) = &game.installed {
            format!("Detected on this PC · {src}")
        } else if game.builtin {
            "Built-in game list · not found on this PC".to_string()
        } else {
            "Game list".to_string()
        };

        let cover_note: AnyElement = match &cover_state {
            crate::cover_art::CoverState::Loading => div()
                .text_size(px(11.0))
                .text_color(c(DIM))
                .line_height(px(16.0))
                .child("Looking for cover art in Steam's image cache and the public Steam CDN…")
                .into_any_element(),
            crate::cover_art::CoverState::Ready(art) => div()
                .text_size(px(11.0))
                .text_color(c(DIM))
                .line_height(px(16.0))
                .child(if art.tall {
                    "Cover art from Steam's image cache or the public Steam CDN (read-only), kept in Noraway's own covers folder for offline use."
                } else {
                    "No tall cover was found, so the wide Steam header is shown. It is kept in Noraway's own covers folder for offline use."
                })
                .into_any_element(),
            crate::cover_art::CoverState::Missing => {
                let retry_key = state_key.clone();
                let retry_name = name.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c(DIM))
                            .line_height(px(16.0))
                            .child("No cover was found for this game. Noraway looked in Steam's image cache and the public Steam store, then showed this title tile. Check the internet connection and try again."),
                    )
                    .child(
                        btn_small(format!("opt-cover-find-{}", game.key), "Find cover again", true).on_click(
                            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                // The next draw starts a fresh lookup for the selected game.
                                crate::cover_art::forget(&retry_key);
                                let shown = retry_name.clone();
                                this.toast(cx, format!("Looking for a cover for {shown}."));
                                cx.notify();
                            }),
                        ),
                    )
                    .into_any_element()
            }
        };

        card()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(20.0))
                    .child(Self::cover_tile(game, &cover_state))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(label("SELECTED GAME"))
                            .child(
                                div()
                                    .text_size(px(28.0))
                                    .font_weight(FontWeight::BOLD)
                                    .line_height(px(34.0))
                                    .child(name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap(px(8.0))
                                    .child(badge(state_word, state_tone))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .text_size(px(12.0))
                                            .text_color(c(MUTED))
                                            .line_height(px(17.0))
                                            .child(state_line),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c(MUTED))
                                    .child(source),
                            )
                            .child(cover_note),
                    ),
            )
            .into_any_element()
    }

    /// Wake the UI while one background cover lookup runs, and stop as soon
    /// as the cover is ready or missing. The lookup itself runs on its own
    /// thread; the page never waits for it.
    fn watch_cover(&self, cx: &mut Context<Self>, state_key: String) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(80))
                    .await;
                let _ = crate::cover_art::drain();
                let loading = matches!(
                    crate::cover_art::state(&state_key),
                    Some(crate::cover_art::CoverState::Loading)
                );
                let _ = this.update(cx, |_app, cx| cx.notify());
                if !loading {
                    break;
                }
            }
        })
        .detach();
    }

    /// Cover state for one game: start a lookup when needed and wake the UI
    /// while it runs. Read-only: Steam's image cache and the public Steam CDN.
    fn cover_for(
        &mut self,
        cx: &mut Context<Self>,
        game: &GameInfo,
        state_key: &str,
    ) -> crate::cover_art::CoverState {
        // Pick up any lookup that finished since the last draw.
        let _ = crate::cover_art::drain();
        if crate::cover_art::state(state_key).is_none() && crate::cover_art::ensure(game, state_key) {
            self.watch_cover(cx, state_key.to_string());
        }
        crate::cover_art::state(state_key).unwrap_or(crate::cover_art::CoverState::Loading)
    }

    /// Game list entry for one key, with a fallback when the list is not loaded yet.
    fn game_info_for(&self, key: &str) -> GameInfo {
        self.shared
            .games
            .iter()
            .find(|g| g.key == key)
            .cloned()
            .unwrap_or_else(|| GameInfo {
                key: key.to_string(),
                name: games::name_for(key),
                common: false,
                builtin: false,
                manual: false,
                installed: None,
                launch: None,
                launcher: None,
            })
    }

    /// One clear question at the top of the window when a game starts and
    /// Noraway sees it: "Do you want to optimize <game>?" with Yes and No.
    /// Shown on every tab except the Optimizer tab, where the "Running right
    /// now" card asks the same question with the cover.
    pub(crate) fn ask_prompt(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(key) = self.optimizer_ask.pending(&self.shared.running_games).map(str::to_string) else {
            return div().into_any_element();
        };
        let game = self.game_info_for(&key);
        let name = game.name.clone();
        let cover = self.cover_for(cx, &game, &key);
        let yes_key = key.clone();
        let no_key = key.clone();
        let yes = btn_primary(format!("opt-ask-yes-{key}"), "Yes").on_click(cx.listener(
            move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.answer_optimizer_ask(cx, &yes_key, true);
            },
        ));
        let no = btn_ghost(format!("opt-ask-no-{key}"), "No").on_click(cx.listener(
            move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.answer_optimizer_ask(cx, &no_key, false);
            },
        ));
        div()
            .id("optimizer-ask")
            .flex()
            .flex_row()
            .items_center()
            .gap(px(14.0))
            .mx(px(22.0))
            .mb(px(8.0))
            .px(px(16.0))
            .py(px(10.0))
            .rounded(px(14.0))
            .bg(ca(GOOD, 0.08))
            .border_1()
            .border_color(ca(GOOD, 0.45))
            .child(Self::cover_tile_sized(&game, &cover, 56.0, 84.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(badge("GAME RUNNING", GOOD))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(MUTED))
                                    .child(format!("{name} started. Nothing is changed yet.")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .child(noraway_core::optimizer::ask_question(&name)),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(MUTED))
                            .line_height(px(16.0))
                            .child(format!("Yes turns on the optimizer switches for {name}. No changes nothing and Noraway will not ask again for this game session.")),
                    ),
            )
            .child(div().flex().items_center().gap(px(8.0)).flex_shrink_0().child(yes).child(no))
            .into_any_element()
    }

    /// Top of the Optimizer tab: the game running right now, with its name and
    /// its cover, and the question "Do you want to optimize <game>?" with Yes
    /// and No. Nothing is changed until Yes.
    pub(crate) fn running_now_banner(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let running = self.shared.running_games.clone();
        let supported = crate::platform::game_detection_supported();
        if running.is_empty() {
            return card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(h2("Running right now"))
                        .child(badge(if supported { "NO GAME RUNNING" } else { "WINDOWS ONLY" }, DIM)),
                )
                .child(div().mt(px(8.0)).child(note_box(
                    if supported {
                        "No game is running right now. When a game starts, Noraway shows it here with its name and cover and asks “Do you want to optimize <game>?”. Every optimizer switch starts off and nothing is changed until you press Yes."
                    } else {
                        "Game detection is Windows only, so Noraway sees no running games here. On Windows it shows the running game here with its cover and asks before it changes anything."
                    },
                    MUTED,
                )))
                .into_any_element();
        }
        // Show the game that still needs an answer first; otherwise the first
        // running game in the list.
        let key = self
            .optimizer_ask
            .pending(&running)
            .map(str::to_string)
            .unwrap_or_else(|| running[0].clone());
        let game = self.game_info_for(&key);
        let name = game.name.clone();
        let cover = self.cover_for(cx, &game, &key);
        let settings = self.state.optimizer_for(&key);
        let status = self.status_for(&key, &name, &settings);
        let answered = self.optimizer_ask.is_answered(&key);
        let others: Vec<String> = running
            .iter()
            .filter(|k| k.as_str() != key.as_str())
            .map(|k| self.game_name(k))
            .collect();

        let mut right = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .gap(px(8.0))
            .child(label("GAME RUNNING NOW"))
            .child(
                div()
                    .text_size(px(26.0))
                    .font_weight(FontWeight::BOLD)
                    .line_height(px(32.0))
                    .child(name.clone()),
            );
        if !settings.enabled && !answered {
            let yes_key = key.clone();
            let no_key = key.clone();
            let yes = btn_primary(format!("opt-ask-yes-{key}"), "Yes").on_click(cx.listener(
                move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.answer_optimizer_ask(cx, &yes_key, true);
                },
            ));
            let no = btn_ghost(format!("opt-ask-no-{key}"), "No").on_click(cx.listener(
                move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.answer_optimizer_ask(cx, &no_key, false);
                },
            ));
            right = right
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(ACCENT))
                        .child(noraway_core::optimizer::ask_question(&name)),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(MUTED))
                        .line_height(px(17.0))
                        .child(format!("Nothing is changed until you press Yes. Yes turns on the optimizer switches for {name}. No changes nothing and Noraway will not ask again for this game session.")),
                )
                .child(div().flex().items_center().gap(px(8.0)).child(yes).child(no));
        } else if settings.enabled {
            right = right
                .child(badge(if status.active { "OPTIMIZING NOW" } else { "OPTIMIZER ON" }, GOOD))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c(MUTED))
                        .line_height(px(17.0))
                        .child(if status.active {
                            format!("You pressed Yes for {name}. Noraway is optimizing {name} right now and puts every value back when it closes.")
                        } else {
                            format!("The optimizer is on for {name}. Noraway applies it while {name} runs and puts every value back when it closes.")
                        }),
                );
        } else {
            right = right
                .child(badge("NO FOR THIS SESSION", MUTED))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c(MUTED))
                        .line_height(px(17.0))
                        .child(format!("You pressed No for {name}. Nothing was changed, and Noraway will not ask again for this game session. To optimize it anyway, turn on its switch in the game card below.")),
                );
        }
        if !others.is_empty() {
            right = right.child(
                div()
                    .text_size(px(11.0))
                    .text_color(c(DIM))
                    .child(format!("Also running: {}.", others.join(", "))),
            );
        }
        card()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(20.0))
                    .child(Self::cover_tile_sized(&game, &cover, 132.0, 198.0))
                    .child(right),
            )
            .into_any_element()
    }

    /// Tall cover tile for one game: the real cover art when it is on disk,
    /// and the styled title tile while it loads, when none is found, or when
    /// the cover file cannot be decoded.
    fn cover_tile(game: &GameInfo, state: &crate::cover_art::CoverState) -> AnyElement {
        Self::cover_tile_sized(game, state, 172.0, 258.0)
    }

    /// Cover tile at any size, used by the selected-game banner, the "Running
    /// right now" card and the ask prompt.
    fn cover_tile_sized(
        game: &GameInfo,
        state: &crate::cover_art::CoverState,
        w: f32,
        h: f32,
    ) -> AnyElement {
        let initial = game
            .name
            .trim()
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "?".to_string());
        let radius = if w < 100.0 { 8.0 } else { 14.0 };
        let shell = div()
            .w(px(w))
            .h(px(h))
            .flex_shrink_0()
            .rounded(px(radius))
            .overflow_hidden()
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER));
        match state {
            crate::cover_art::CoverState::Ready(art) => {
                let title = game.name.clone();
                let key = game.key.clone();
                let fallback_initial = initial.clone();
                let picture = img(art.path.clone())
                    .w(px(w))
                    .h(px(h))
                    .object_fit(if art.tall { ObjectFit::Cover } else { ObjectFit::Contain })
                    .with_fallback(move || {
                        cover_fallback_tile(title.clone(), fallback_initial.clone(), key.clone(), None, w, h)
                    });
                shell.child(picture).into_any_element()
            }
            crate::cover_art::CoverState::Loading => shell
                .child(cover_fallback_tile(
                    game.name.clone(),
                    initial,
                    game.key.clone(),
                    Some("Finding cover…"),
                    w,
                    h,
                ))
                .into_any_element(),
            crate::cover_art::CoverState::Missing => shell
                .child(cover_fallback_tile(game.name.clone(), initial, game.key.clone(), None, w, h))
                .into_any_element(),
        }
    }
}

/// Dark tint for the title tile, chosen from the game key so every game keeps
/// the same colours. The colours stay dark in every theme so white text keeps
/// a good contrast.
fn cover_tint(key: &str) -> (Hsla, Hsla) {
    let mut hash: u32 = 2166136261;
    for b in key.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    const TOPS: [u32; 8] = [
        0x2b3f66, 0x4a2e5c, 0x1f4a44, 0x5a3a28, 0x3a3f55, 0x552c3a, 0x214863, 0x454326,
    ];
    let top = TOPS[(hash as usize) % TOPS.len()];
    (c(top), c(0x0e0f12))
}

/// Clean styled title tile: a dark tinted gradient, a large initial and the
/// game title (up to three lines). Used while a cover loads, when none is
/// found, and when a cover file cannot be decoded.
fn cover_fallback_tile(
    title: String,
    initial: String,
    key: String,
    note: Option<&'static str>,
    w: f32,
    h: f32,
) -> AnyElement {
    let (top, bottom) = cover_tint(&key);
    let small = w < 100.0;
    let pad = if small { 6.0 } else { 12.0 };
    let init_px = (w * 0.45).clamp(16.0, 78.0);
    let title_px = (w * 0.07).clamp(8.0, 12.0);
    let mut tile = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .w(px(w))
        .h(px(h))
        .p(px(pad))
        .bg(linear_gradient(
            165.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bottom, 1.0),
        ));
    if let Some(text) = note {
        tile = tile.child(
            div()
                .w_full()
                .text_center()
                .text_size(px(if small { 7.5 } else { 10.0 }))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ca(0xffffff, 0.72))
                .child(text),
        );
    }
    tile.child(
        div()
            .flex_1()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_size(px(init_px))
                    .font_weight(FontWeight::BOLD)
                    .line_height(px(init_px + 5.0))
                    .text_color(ca(0xffffff, 0.9))
                    .child(initial),
            ),
    )
    .child(
        div()
            .w_full()
            .text_center()
            .text_size(px(title_px))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ca(0xffffff, 0.94))
            .line_height(px(title_px + 4.0))
            .line_clamp(if small { 2 } else { 3 })
            .child(title),
    )
    .into_any_element()
}
