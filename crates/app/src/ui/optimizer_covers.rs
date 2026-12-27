//! Cover library grid for the Optimizer screen: tall cover tiles for every
//! installed game (Steam, Epic Games, GOG, EA, Ubisoft and the app list) and
//! every game added by hand, in a grid that fits the window width and scrolls.
//! Click a cover to select that game. The selected tile has an accent border
//! and a SELECTED marker; a game that is running now has a green border and a
//! RUNNING NOW marker.
//!
//! Covers come from Noraway's own covers folder first (kept by `cover_art`),
//! then from the background queue. Only the tiles on screen start at once;
//! the rest wait quietly in the queue (two workers at most).

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::prelude::*;
use gpui::*;
use noraway_core::types::*;

use super::super::super::super::theme::*;
use super::super::super::super::widgets::*;
use super::super::super::super::NorawayApp;
use super::cover_fallback_tile;

/// Tile size: tall portrait, 2:3 like a game library cover.
const TILE_W: f32 = 132.0;
const TILE_H: f32 = 198.0;
/// First tiles on screen at once (two rows of up to 8): these load first.
const VISIBLE_TILES: usize = 16;
/// Scroll viewport height: two rows of tiles plus the gap between them.
const GRID_H: f32 = 424.0;

/// True after the cover grid picked its starting game this run.
static GRID_AUTO: AtomicBool = AtomicBool::new(false);
/// True while the cover grid redraw task (see `watch_grid_covers`) runs.
static GRID_WATCHING: AtomicBool = AtomicBool::new(false);

impl NorawayApp {
    /// Every game the cover grid shows: all installed games found by the scan
    /// (Steam, Epic Games, GOG, EA, Ubisoft and the app list) plus every game
    /// added by hand. Built-in catalog games that are not installed are not
    /// shown here.
    pub(crate) fn cover_grid_games(&self) -> Vec<GameInfo> {
        self.shared
            .games
            .iter()
            .filter(|g| g.manual || g.installed.is_some())
            .cloned()
            .collect()
    }

    /// True after the cover grid picked its starting game this run.
    pub(crate) fn cover_grid_auto_done(&self) -> bool {
        GRID_AUTO.load(Ordering::Relaxed)
    }

    /// Remember that the cover grid picked its starting game this run.
    pub(crate) fn cover_grid_mark_auto(&self) {
        GRID_AUTO.store(true, Ordering::Relaxed);
    }

    /// Cover grid card at the top of the Optimizer tab.
    pub(crate) fn cover_library_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let _ = crate::cover_art::drain();
        let games = self.cover_grid_games();
        let running = self.shared.running_games.clone();
        let selected_key = self.optimizer_game.clone();
        let running_count = games.iter().filter(|g| running.iter().any(|k| k == &g.key)).count();

        let mut grid = div()
            .id("opt-cover-grid")
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(12.0))
            .w_full();
        if games.len() > 8 {
            // More than one row even on the widest window: keep two rows in
            // view and scroll for the rest.
            grid = grid.h(px(GRID_H)).overflow_y_scroll();
        }

        if games.is_empty() {
            return card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(h2("Game library"))
                        .child(badge("NO GAMES YET", DIM)),
                )
                .child(div().mt(px(8.0)).child(note_box(
                    if crate::platform::game_detection_supported() {
                        "No installed game was found yet and no game was added by hand. Press “Scan for installed games” below. Noraway reads your Steam, Epic Games, GOG, EA and Ubisoft game lists, then shows a cover tile here for every game it finds."
                    } else {
                        "Installed-game detection is Windows only, so no cover tile is shown on this system. Games you add by hand on this tab still get a cover tile."
                    },
                    MUTED,
                )))
                .into_any_element();
        }

        for (i, game) in games.iter().enumerate() {
            let visible = i < VISIBLE_TILES;
            let state = crate::cover_art::grid_state(game, &game.key, visible);
            let selected = game.key == selected_key;
            let is_running = running.iter().any(|k| k == &game.key);
            grid = grid.child(self.cover_grid_tile(cx, game, state.as_ref(), selected, is_running));
        }

        if crate::cover_art::has_pending() {
            self.watch_grid_covers(cx);
        }

        // Pick the profile the selected game loads when it opens.
        let picker = games
            .iter()
            .find(|g| g.key == selected_key)
            .map(|g| {
                let key = g.key.clone();
                let name = g.name.clone();
                self.profile_picker(cx, &key, &name)
            });
        let mut card_el = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(h2("Game library"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when(running_count > 0, |d| {
                                d.child(badge(format!("{running_count} RUNNING NOW"), GOOD))
                            })
                            .child(badge(format!("{} GAMES", games.len()), MUTED)),
                    ),
            )
            .child(
                div()
                    .mt(px(6.0))
                    .text_size(px(11.5))
                    .text_color(c(MUTED))
                    .line_height(px(17.0))
                    .child("Every installed game Noraway found on this PC (Steam, Epic Games, GOG, EA, Ubisoft) and every game you added by hand. Click a cover to select that game: its switches, its startup profile and its live status are shown below. A green border and the RUNNING NOW marker show a game that is running now. Covers load on screen first and are kept in Noraway's covers folder."),
            )
            .child(div().mt(px(12.0)).child(grid));
        if let Some(picker) = picker {
            card_el = card_el.child(
                div()
                    .mt(px(12.0))
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(c(BORDER_SOFT))
                    .child(picker),
            );
        }
        card_el.into_any_element()
    }

    /// Wake the UI while queued cover lookups finish, then stop. The lookups
    /// run on the cover_art worker threads; this task only redraws.
    fn watch_grid_covers(&mut self, cx: &mut Context<Self>) {
        if GRID_WATCHING.swap(true, Ordering::AcqRel) {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(120))
                    .await;
                let changed = crate::cover_art::drain();
                let pending = crate::cover_art::has_pending();
                let _ = this.update(cx, |_app, cx| {
                    if changed {
                        cx.notify();
                    }
                });
                if !pending {
                    GRID_WATCHING.store(false, Ordering::Release);
                    break;
                }
            }
        })
        .detach();
    }

    /// One tall cover tile. Real cover art when it is on disk, the styled
    /// title tile while it loads or when no cover is found. Both are tall
    /// portrait tiles and show the game title.
    fn cover_grid_tile(
        &self,
        cx: &mut Context<Self>,
        game: &GameInfo,
        state: Option<&crate::cover_art::CoverState>,
        selected: bool,
        running: bool,
    ) -> AnyElement {
        let name = game.name.clone();
        let key = game.key.clone();
        let initial = name
            .trim()
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "?".to_string());

        let art: AnyElement = match state {
            Some(crate::cover_art::CoverState::Ready(art)) => {
                let title = name.clone();
                let fallback_initial = initial.clone();
                let fallback_key = key.clone();
                let picture = img(art.path.clone())
                    .w(px(TILE_W))
                    .h(px(TILE_H))
                    .object_fit(if art.tall { ObjectFit::Cover } else { ObjectFit::Contain })
                    .with_fallback(move || {
                        cover_fallback_tile(title.clone(), fallback_initial.clone(), fallback_key.clone(), None, TILE_W, TILE_H)
                    });
                div()
                    .relative()
                    .w(px(TILE_W))
                    .h(px(TILE_H))
                    .child(picture)
                    .child(
                        div()
                            .absolute()
                            .left(px(0.0))
                            .right(px(0.0))
                            .bottom(px(0.0))
                            .px(px(8.0))
                            .pt(px(22.0))
                            .pb(px(8.0))
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(ca(0x000000, 0.0), 0.0),
                                linear_color_stop(ca(0x000000, 0.88), 1.0),
                            ))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c(0xffffff))
                                    .line_height(px(15.0))
                                    .line_clamp(2)
                                    .child(name.clone()),
                            ),
                    )
                    .into_any_element()
            }
            Some(crate::cover_art::CoverState::Loading) => cover_fallback_tile(
                name.clone(),
                initial.clone(),
                key.clone(),
                Some("Finding cover…"),
                TILE_W,
                TILE_H,
            ),
            _ => cover_fallback_tile(name.clone(), initial.clone(), key.clone(), None, TILE_W, TILE_H),
        };

        // Selected uses the accent border; running (when not selected) uses
        // the green border. Both get a marker pill at the top of the tile.
        let highlight = if selected { ACCENT } else { GOOD };
        let mut badges = div()
            .absolute()
            .top(px(6.0))
            .left(px(6.0))
            .right(px(6.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(4.0));
        if selected {
            badges = badges.child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(999.0))
                    .bg(c(ACCENT))
                    .text_color(c(ACCENT_INK))
                    .text_size(px(9.0))
                    .font_weight(FontWeight::BOLD)
                    .child("SELECTED"),
            );
        }
        if running {
            badges = badges.child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(999.0))
                    .bg(c(GOOD))
                    .text_color(c(0x0d0d0f))
                    .text_size(px(9.0))
                    .font_weight(FontWeight::BOLD)
                    .whitespace_nowrap()
                    .child("RUNNING NOW"),
            );
        }

        let click_key = key.clone();
        div()
            .id(SharedString::from(format!("opt-cover-{key}")))
            .relative()
            .w(px(TILE_W))
            .h(px(TILE_H))
            .flex_shrink_0()
            .rounded(px(12.0))
            .overflow_hidden()
            .bg(c(INSET))
            .border_1()
            .border_color(if selected || running { c(highlight) } else { c(BORDER) })
            .when(selected || running, |d| d.border_2())
            .cursor_pointer()
            .hover(|s| s.border_color(c(ACCENT)))
            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.optimizer_game = click_key.clone();
                this.cover_grid_mark_auto();
                cx.notify();
            }))
            .child(art)
            .when(selected || running, |d| d.child(badges))
            .into_any_element()
    }
}
