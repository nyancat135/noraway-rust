//! Root view: header, toast pill, drag listener and the Render impl.

use std::time::Duration;

use gpui::prelude::*;
use gpui::*;

use super::theme::*;
use super::widgets::*;
use super::{NorawayApp, Screen, CONTENT_MAX_W};

impl NorawayApp {
    // ---------- root view ----------

    fn header(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut tabs = seg_group();
        for screen in Screen::ALL {
            let active = self.state.started && self.screen == screen;
            tabs = tabs.child(
                seg_item(format!("tab-{}", screen.tab()), screen.tab(), active).on_click(
                    cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _window, cx| {
                        // The tabs do not open the app while the welcome screen is up.
                        if !this.state.started {
                            return;
                        }
                        this.name_error = false;
                        if this.screen != screen {
                            this.anim_seq += 1;
                        }
                        if screen == Screen::Optimizer {
                            this.refresh_readiness(cx);
                        }
                        this.editing = None;
                        this.screen = screen;
                        this.edit(cx, |s| s.started = true);
                    }),
                ),
            );
        }

        let logo = div()
            .id("logo")
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _window, cx| {
                // The logo locks the app and goes back to the name screen.
                if !this.state.started {
                    return;
                }
                this.logout_account(cx);
            }))
            .child(
                div()
                    .size(px(34.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(11.0))
                    .bg(c(0x1b1c20))
                    .border_1()
                    .border_color(c(BORDER))
                    .text_size(px(16.0))
                    .font_weight(FontWeight::BOLD)
                    .child("N")
                    .with_animation(
                        ElementId::Name(SharedString::from("logo-in")),
                        Animation::new(Duration::from_millis(360)).with_easing(ease_out_quad),
                        |el, delta| el.opacity(delta),
                    ),
            )
            .child(
                div()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::BOLD)
                    .child("Noraway"),
            );

        let win_btn = |id: &'static str, area: WindowControlArea, glyph: &'static str, close: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .window_control_area(area)
                .size(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.0))
                .text_size(px(12.0))
                .text_color(c(MUTED))
                .cursor_pointer()
                .when(close, |d| d.hover(|s| s.bg(c(0x7c2a2a)).text_color(c(TEXT))))
                .when(!close, |d| d.hover(|s| s.bg(c(HOVER)).text_color(c(TEXT))))
                .child(glyph)
                .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, window, _cx| match area {
                    WindowControlArea::Close => {
                        if this.state.tray.close_to_tray && crate::platform::tray_supported() {
                            this.save_now();
                            crate::platform::tray_hide();
                        } else {
                            window.remove_window();
                        }
                    }
                    WindowControlArea::Max => window.zoom_window(),
                    WindowControlArea::Min => window.minimize_window(),
                    WindowControlArea::Drag => {}
                }))
        };

        // The top bar keeps the earlier layout: logo and tabs on the left with
        // the same sizes and spacing, the update/admin chip and the window
        // buttons on the right. Only the empty space between the tabs and the
        // right-hand buttons is a window drag area. On Windows a Drag area
        // answers the hit test with HTCAPTION, so any button inside a Drag area
        // would get no clicks.
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(64.0))
            .px(px(22.0))
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .items_center()
                    .gap(px(18.0))
                    .child(logo)
                    .when(self.state.started, |d| d.child(tabs)),
            )
            .child(
                div()
                    .id("titlebar-drag")
                    .flex_1()
                    .h_full()
                    .min_w(px(12.0))
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(10.0))
                    .mr(px(6.0))
                    .child(self.header_update_chip(cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(4.0))
                    .child(win_btn("win-min", WindowControlArea::Min, "–", false, cx))
                    .child(win_btn("win-max", WindowControlArea::Max, "□", false, cx))
                    .child(win_btn("win-close", WindowControlArea::Close, "✕", true, cx)),
            )
            .into_any_element()
    }

    fn toast_element(&self) -> AnyElement {
        let Some((seq, text)) = &self.toast else {
            return div().into_any_element();
        };
        div()
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(26.0))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("toast-pill")
                    .px(px(18.0))
                    .py(px(10.0))
                    .rounded(px(999.0))
                    .bg(c(ACCENT))
                    .text_color(c(ACCENT_INK))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::BOLD)
                    .shadow_lg()
                    .child(text.clone())
                    .with_animation(
                        ElementId::Name(SharedString::from(format!("toast-in-{seq}"))),
                        Animation::new(Duration::from_millis(200)).with_easing(ease_out_quad),
                        |el, delta| el.opacity(delta).mt(px(10.0 * (1.0 - delta))),
                    ),
            )
            .into_any_element()
    }

    /// Invisible canvas that listens for window mouse moves while a slider is dragged.
    fn drag_listener(&self, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity();
        canvas(
            |_, _, _| {},
            move |_, _, window, _cx| {
                let e = entity.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Bubble && ev.dragging() {
                        let _ = e.update(cx, |app: &mut NorawayApp, cx| app.drag_to(ev.position.x, cx));
                    }
                });
                let e = entity.clone();
                window.on_mouse_event(move |_ev: &MouseUpEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Bubble {
                        let _ = e.update(cx, |app: &mut NorawayApp, cx| app.end_drag(cx));
                    }
                });
            },
        )
        .into_any_element()
    }
}

impl NorawayApp {
    /// Soft character art background for the two optional character looks
    /// (Midnight blade and Moonlight blade). It fills the whole window behind
    /// every screen: a large, soft picture that is faded into the look's
    /// colours at the edges, so the cards, controls and text stay readable.
    /// Every other style draws nothing.
    fn character_background(&self) -> AnyElement {
        let style = self.state.theme.style;
        let Some(art) = style.character_art() else {
            return div().into_any_element();
        };
        let path = SharedString::from(format!("characters/{art}"));
        // 0x0d0d0f is the default background value: `c()` and `ca()` map it to
        // the active look's own background colour, so the fade matches the look.
        div()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(0.0))
            .overflow_hidden()
            .child(
                // Large, soft art layer: taller than the window so the model
                // fills more of the screen, anchored to the right side.
                div()
                    .absolute()
                    .top(px(0.0))
                    .right(px(0.0))
                    .w(relative(0.78))
                    .h(relative(1.16))
                    .opacity(0.68)
                    .child(
                        img(path)
                            .absolute()
                            .top(px(0.0))
                            .left(px(0.0))
                            .right(px(0.0))
                            .bottom(px(0.0))
                            .w_full()
                            .h_full()
                            .object_fit(ObjectFit::Contain)
                            .with_fallback(|| div().into_any_element()),
                    ),
            )
            // Faint dark (Midnight blade) or light (Moonlight blade) veil.
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .bottom(px(0.0))
                    .bg(ca(0x0d0d0f, 0.28)),
            )
            // Fade the left side into the look background so the tabs, header
            // and left column sit on a calm surface.
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .bottom(px(0.0))
                    .bg(linear_gradient(
                        90.0,
                        linear_color_stop(ca(0x0d0d0f, 1.0), 0.0),
                        linear_color_stop(ca(0x0d0d0f, 0.0), 0.56),
                    )),
            )
            // Fade the top edge a little so the header stays easy to read.
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .bottom(px(0.0))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(ca(0x0d0d0f, 0.75), 0.0),
                        linear_color_stop(ca(0x0d0d0f, 0.0), 0.10),
                    )),
            )
            // Fade the bottom edge into the look background.
            .child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .bottom(px(0.0))
                    .bg(linear_gradient(
                        0.0,
                        linear_color_stop(ca(0x0d0d0f, 1.0), 0.0),
                        linear_color_stop(ca(0x0d0d0f, 0.0), 0.42),
                    )),
            )
            .into_any_element()
    }
}

impl Render for NorawayApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body: AnyElement = if !self.state.started {
            self.start_screen(cx)
        } else {
            let screen_body: AnyElement = match self.screen {
                Screen::Tools => self.tools_screen(cx),
                Screen::Speed => self.speed_screen(cx),
                Screen::Optimizer => {
                    let screen = self.optimizer_screen(cx);
                    let admin = self.admin_card(cx, "optimizer");
                    div().flex().flex_col().gap(px(16.0)).child(admin).child(screen).into_any_element()
                }
                Screen::Mouse => self.mouse_screen(cx),
                Screen::Crosshair => self.crosshair_screen(cx),
                Screen::Appearance => {
                    let screen = self.appearance_screen(cx);
                    let update = self.update_card(cx);
                    let admin = self.admin_card(cx, "theme");
                    let account = self.account_card(cx);
                    let profiles = self.profiles_card(cx);
                    let backup = self.backup_card(cx);
                    let tray = self.tray_card(cx);
                    let diag = self.diagnostics_card(cx);
                    // Theme styles, character looks and the see-through
                    // slider come first; the Profiles card is last.
                    div()
                        .flex()
                        .flex_col()
                        .child(screen)
                        .child(div().mt(px(16.0)).child(update))
                        .child(div().mt(px(16.0)).child(admin))
                        .child(div().mt(px(16.0)).child(account))
                        .child(div().mt(px(16.0)).child(backup))
                        .child(div().mt(px(16.0)).child(tray))
                        .child(div().mt(px(16.0)).child(diag))
                        .child(div().mt(px(16.0)).child(profiles))
                        .into_any_element()
                }
            };
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.0))
                .child(self.tour_card(cx))
                .child(screen_body)
                .into_any_element()
        };
        let toast = self.toast_element();
        // When a game starts and Noraway sees it, ask one clear question at the
        // top of the window on every tab except the Optimizer tab, where the
        // "Running right now" card asks the same question with the cover.
        let ask_bar: AnyElement = if self.state.started && self.screen != Screen::Optimizer {
            self.ask_prompt(cx)
        } else {
            div().into_any_element()
        };
        let listener = self.drag_listener(cx);
        let animate = self.state.theme.animations;
        let anim_key = format!("screen-{}-{}", self.screen.tab(), self.anim_seq);
        let content = div()
            .id("content")
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .overflow_y_scroll()
            .px(px(22.0))
            .pb(px(26.0))
            .pt(px(4.0));
        let framed = if animate {
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.0))
                .child(body)
                .with_animation(
                    ElementId::Name(SharedString::from(anim_key)),
                    Animation::new(Duration::from_millis(190)).with_easing(ease_out_quad),
                    |el, delta| el.opacity(delta).mt(px(8.0 * (1.0 - delta))),
                )
                .into_any_element()
        } else {
            body
        };
        // Keep every screen at its design width and centre it when the window
        // is wider (for example maximised), so cards and columns do not stretch.
        let content = content
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .min_w(px(0.0))
                    .max_w(px(CONTENT_MAX_W))
                    .child(framed),
            )
            .into_any_element();
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(c(BG))
            .text_color(c(TEXT))
            .text_size(px(13.5))
            .font_family("Segoe UI")
            .overflow_hidden()
            .child(self.character_background())
            .child(self.header(cx))
            .child(self.update_banner(cx))
            .child(ask_bar)
            .child(content)
            .child(div().size(px(0.0)).child(listener))
            .child(toast)
    }
}
