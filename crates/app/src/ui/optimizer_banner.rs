//! Cover banner card for the Optimizer screen: the selected game as a tall
//! cover (or a clean title tile), the game title and what the optimizer is
//! doing for it now: Off, Boosting, Restored, Watching, Needs admin, Error.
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
        // Pick up any lookup that finished since the last draw.
        let _ = crate::cover_art::drain();
        if crate::cover_art::state(&state_key).is_none() && crate::cover_art::ensure(game, &state_key) {
            self.watch_cover(cx, state_key.clone());
        }
        let cover_state = crate::cover_art::state(&state_key)
            .unwrap_or(crate::cover_art::CoverState::Loading);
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
                format!("Optimizer is off for {name}. Nothing is watched or changed."),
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
                format!("The switches are on. The boost starts by itself when {name} starts."),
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

    /// Tall cover tile for one game: the real cover art when it is on disk,
    /// and the styled title tile while it loads, when none is found, or when
    /// the cover file cannot be decoded.
    fn cover_tile(game: &GameInfo, state: &crate::cover_art::CoverState) -> AnyElement {
        let initial = game
            .name
            .trim()
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "?".to_string());
        let shell = div()
            .w(px(172.0))
            .h(px(258.0))
            .flex_shrink_0()
            .rounded(px(14.0))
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
                    .w(px(172.0))
                    .h(px(258.0))
                    .object_fit(if art.tall { ObjectFit::Cover } else { ObjectFit::Contain })
                    .with_fallback(move || {
                        cover_fallback_tile(title.clone(), fallback_initial.clone(), key.clone(), None)
                    });
                shell.child(picture).into_any_element()
            }
            crate::cover_art::CoverState::Loading => shell
                .child(cover_fallback_tile(
                    game.name.clone(),
                    initial,
                    game.key.clone(),
                    Some("Finding cover…"),
                ))
                .into_any_element(),
            crate::cover_art::CoverState::Missing => shell
                .child(cover_fallback_tile(game.name.clone(), initial, game.key.clone(), None))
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
) -> AnyElement {
    let (top, bottom) = cover_tint(&key);
    let mut tile = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .w(px(172.0))
        .h(px(258.0))
        .p(px(12.0))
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
                .text_size(px(10.0))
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
                    .text_size(px(78.0))
                    .font_weight(FontWeight::BOLD)
                    .line_height(px(84.0))
                    .text_color(ca(0xffffff, 0.9))
                    .child(initial),
            ),
    )
    .child(
        div()
            .w_full()
            .text_center()
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ca(0xffffff, 0.94))
            .line_height(px(16.0))
            .line_clamp(3)
            .child(title),
    )
    .into_any_element()
}
