//! Welcome / name screen: the local name "login", the "Hello <name>" greeting
//! and the short fade-out before the app opens.

use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::*;

use super::theme::*;
use super::updates;
use super::widgets::*;
use super::{Field, FieldStyle, NorawayApp, Screen, NAME_MAX};

/// Steps of the welcome screen (the local name "login"): the name form, the
/// "Hello <name>" greeting and the short fade-out before the app opens.
#[derive(Clone, Debug)]
pub enum WelcomePhase {
    /// The name form is showing. The app is locked.
    Name,
    /// "Hello <name>" is showing. `started` is when the reveal began.
    Hello { name: String, started: Instant },
    /// The welcome screen slides away before the unlocked app opens.
    Leaving { name: String, started: Instant },
}

/// One letter: fade and slide up time on the shared reveal timeline.
const HELLO_REVEAL_MS: u64 = 520;
/// Start time of the next letter (shortened for long names).
const HELLO_STAGGER_MS: f32 = 26.0;
const HELLO_STAGGER_MAX_MS: f32 = 260.0;
/// The full "Hello <name>" line stays for about a second.
const HELLO_HOLD_MS: u64 = 1000;
/// The welcome screen slides and fades away in this time.
const HELLO_LEAVE_MS: u64 = 280;

/// Trim a name, collapse runs of spaces and keep it to `NAME_MAX` characters.
pub fn clean_name(raw: &str) -> String {
    let joined = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = joined.chars().take(NAME_MAX).collect();
    cut.trim_end().to_string()
}

/// Total start delay of the last letter of "Hello <name>".
fn hello_stagger_total(name: &str) -> f32 {
    let n = "Hello ".chars().count() + name.chars().count();
    if n <= 1 {
        0.0
    } else {
        (HELLO_STAGGER_MS * (n - 1) as f32).min(HELLO_STAGGER_MAX_MS)
    }
}

impl NorawayApp {
    // ---------- welcome screen (local name "login") ----------

    /// The name as typed in the active name field, trimmed and cleaned.
    fn name_from_input(&self) -> String {
        let raw = if self.editing == Some(Field::PlayerName) {
            self.edit_text.clone()
        } else {
            self.name_draft.clone()
        };
        clean_name(&raw)
    }

    /// Confirm the name on the welcome screen: save it and start the Hello greeting.
    pub fn submit_welcome(&mut self, cx: &mut Context<Self>) -> bool {
        if self.state.started || !matches!(self.welcome_phase, WelcomePhase::Name) {
            return true; // already past the name form
        }
        let name = self.name_from_input();
        if name.is_empty() {
            self.name_error = true;
            cx.notify();
            return false;
        }
        self.name_error = false;
        self.name_draft = name.clone();
        self.editing = None;
        self.edit_text.clear();
        // The trimmed name is saved at once; the greeting runs before the app opens.
        self.edit(cx, |s| s.profile_name = name.clone());
        self.welcome_seq += 1;
        let started = Instant::now();
        self.welcome_phase = WelcomePhase::Hello { name, started };
        cx.notify();
        true
    }

    /// Save the name changed in the name card (Settings). Empty names are refused.
    pub fn save_account_name(&mut self, cx: &mut Context<Self>) -> bool {
        let name = self.name_from_input();
        if name.is_empty() {
            self.name_error = true;
            cx.notify();
            return false;
        }
        self.name_error = false;
        self.name_draft = name.clone();
        self.editing = None;
        self.edit_text.clear();
        self.edit(cx, |s| s.profile_name = name);
        true
    }

    /// Log out: lock the app and show the name screen again. The last name stays filled in.
    pub fn logout_account(&mut self, cx: &mut Context<Self>) {
        self.welcome_phase = WelcomePhase::Name;
        self.name_error = false;
        self.editing = None;
        self.edit_text.clear();
        self.name_draft = self.state.profile_name.clone();
        self.screen = Screen::Crosshair;
        self.anim_seq += 1;
        self.edit(cx, |s| s.started = false);
    }

    /// Drive the welcome screen timers: Hello holds for about a second, then fades out.
    pub fn poll_welcome(&mut self, cx: &mut Context<Self>) {
        if self.state.started {
            return;
        }
        let (leaving, name, elapsed) = match &self.welcome_phase {
            WelcomePhase::Name => return,
            WelcomePhase::Hello { name, started } => (false, name.clone(), started.elapsed()),
            WelcomePhase::Leaving { name, started } => (true, name.clone(), started.elapsed()),
        };
        let animate = self.state.theme.animations && !cx.reduce_motion();
        if !leaving {
            let total_reveal = HELLO_REVEAL_MS as f32 + hello_stagger_total(&name);
            let reveal = if animate {
                Duration::from_millis(total_reveal.round() as u64)
            } else {
                Duration::ZERO
            };
            if elapsed >= reveal + Duration::from_millis(HELLO_HOLD_MS) {
                self.welcome_phase = WelcomePhase::Leaving { name, started: Instant::now() };
                cx.notify();
            }
        } else {
            let leave = if animate {
                Duration::from_millis(HELLO_LEAVE_MS)
            } else {
                Duration::ZERO
            };
            if elapsed >= leave {
                self.welcome_phase = WelcomePhase::Name;
                // A fresh page animation: the unlocked app fades in.
                self.anim_seq += 1;
                self.edit(cx, |s| s.started = true);
                cx.notify();
            }
        }
    }

    /// The left art panel of the welcome screen. The optional character looks
    /// show their character art (or the user's own picture) and caption; every
    /// other style keeps the usual "N" panel.
    fn welcome_art(&self) -> Div {
        let style = self.state.theme.style;
        if style.character_art().is_some() {
            let picture = self.art_source(style);
            return div()
                .flex()
                .flex_col()
                .w(relative(0.26))
                .min_w(px(300.0))
                .max_w(px(460.0))
                .flex_shrink_0()
                .bg(c(0x111216))
                .border_r_1()
                .border_color(c(BORDER_SOFT))
                .overflow_hidden()
                .child(
                    img(picture)
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .object_fit(ObjectFit::Cover)
                        .with_fallback(|| {
                            div()
                                .w_full()
                                .flex_1()
                                .min_h(px(0.0))
                                .bg(c(0x22242b))
                                .into_any_element()
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .p(px(20.0))
                        .child(label(style.name().to_uppercase()))
                        .child(div().text_size(px(11.0)).text_color(c(DIM)).child(style.look_caption())),
                );
        }
        div()
            .flex()
            .flex_col()
            .justify_between()
            .w(relative(0.26))
            .min_w(px(300.0))
            .max_w(px(460.0))
            .flex_shrink_0()
            .p(px(28.0))
            .bg(c(0x111216))
            .border_r_1()
            .border_color(c(BORDER_SOFT))
            .child(label("CROSSHAIR · INPUT SPEED · OPTIMIZER"))
            .child(
                div()
                    .flex()
                    .justify_center()
                    .text_size(px(150.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(0x22242b))
                    .child("N"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().text_size(px(16.0)).font_weight(FontWeight::BOLD).child("Noraway"))
                    .child(div().text_size(px(11.5)).text_color(c(DIM)).child("Rust edition · GPUI")),
            )
    }

    /// The big "Hello <name>" line. Each letter fades in and slides up, one after another.
    fn hello_panel(&self, name: &str, animate: bool) -> AnyElement {
        let mut chars: Vec<(String, bool)> = Vec::new();
        for ch in "Hello ".chars() {
            chars.push((ch.to_string(), false));
        }
        for ch in name.chars() {
            chars.push((ch.to_string(), true));
        }
        let n = chars.len();
        let total_stagger = hello_stagger_total(name);
        let step = if n > 1 { total_stagger / (n - 1) as f32 } else { 0.0 };
        let total_ms = HELLO_REVEAL_MS as f32 + total_stagger;
        let mut line = div().flex().flex_row().flex_wrap().items_center();
        for (i, (ch, is_name)) in chars.into_iter().enumerate() {
            let shown = if ch == " " { "\u{00a0}".to_string() } else { ch };
            let letter = div()
                .flex_shrink_0()
                .text_size(px(46.0))
                .line_height(px(54.0))
                .font_weight(FontWeight::BOLD)
                .text_color(if is_name { c(ACCENT) } else { c(TEXT) })
                .child(shown);
            let letter = if animate {
                let start_ms = i as f32 * step;
                let seq = self.welcome_seq;
                letter
                    .with_animation(
                        ElementId::Name(SharedString::from(format!("hello-char-{seq}-{i}"))),
                        Animation::new(Duration::from_millis(total_ms.round() as u64)),
                        move |el, delta| {
                            let local = ((delta * total_ms - start_ms) / HELLO_REVEAL_MS as f32).clamp(0.0, 1.0);
                            let v = ease_out_quad(local);
                            el.opacity(v).mt(px(14.0 * (1.0 - v)))
                        },
                    )
                    .into_any_element()
            } else {
                letter.into_any_element()
            };
            line = line.child(letter);
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .justify_center()
            .gap(px(10.0))
            .p(px(36.0))
            .child(label("WELCOME"))
            .child(line)
            .into_any_element()
    }

    pub fn start_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let animate = self.state.theme.animations && !cx.reduce_motion();
        let phase_name = match &self.welcome_phase {
            WelcomePhase::Name => None,
            WelcomePhase::Hello { name, .. } | WelcomePhase::Leaving { name, .. } => Some(name.clone()),
        };
        let leaving = matches!(self.welcome_phase, WelcomePhase::Leaving { .. });
        if let Some(name) = phase_name {
            // Same welcome card, now with the big "Hello <name>" line.
            let page = div()
                .flex()
                .justify_center()
                .pt(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .rounded(px(24.0))
                        .bg(c(CARD))
                        .border_1()
                        .border_color(c(BORDER))
                        .overflow_hidden()
                        .child(self.welcome_art())
                        .child(self.hello_panel(&name, animate)),
                );
            return if leaving && animate {
                page.with_animation(
                    ElementId::Name(SharedString::from(format!("welcome-leave-{}", self.welcome_seq))),
                    Animation::new(Duration::from_millis(HELLO_LEAVE_MS)),
                    |el, delta| el.opacity(1.0 - delta).mt(px(-18.0 * delta)),
                )
                .into_any_element()
            } else {
                page.into_any_element()
            };
        }

        let art = self.welcome_art();
        let has_name = !self.name_draft.trim().is_empty();
        let welcome = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(18.0))
            .rounded(px(14.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::BOLD)
                    .child(if has_name { "Welcome back" } else { "Welcome" }),
            )
            .child(muted("Enter your name to open Noraway. No password and no account. The name stays on this PC only."))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(label("YOUR NAME"))
                    .child(self.field(cx, Field::PlayerName, FieldStyle::Input, "Your name"))
                    .when(self.name_error, |d| {
                        d.child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(WARN))
                                .child("Enter your name to continue."),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(label("VALID UNTIL"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child("Never expires"))
                            .child(badge("FREE · OFFLINE", GOOD)),
                    ),
            );

        let unlock = btn_primary("unlock-btn", "Unlock & start").on_click(cx.listener(
            |this: &mut NorawayApp, _: &ClickEvent, window, cx| {
                if !this.submit_welcome(cx) {
                    // Keep the field ready so the person can type the name at once.
                    if this.editing.is_none() {
                        this.begin_edit(Field::PlayerName, window, cx);
                    } else {
                        window.focus(&this.input_focus, cx);
                    }
                    this.name_error = true;
                    cx.notify();
                }
            },
        ));
        let another = btn_ghost("another-name-btn", "Use another name").on_click(cx.listener(
            |this: &mut NorawayApp, _: &ClickEvent, window, cx| {
                this.name_error = false;
                this.name_draft.clear();
                this.begin_edit(Field::PlayerName, window, cx);
                cx.notify();
            },
        ));
        let update_notice = div()
            .mt(px(4.0))
            .p(px(14.0))
            .rounded(px(12.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .child(self.update_notice(cx, "start-update"));
        let admin_notice = if updates::admin_supported() {
            div()
                .p(px(14.0))
                .rounded(px(12.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .child(self.admin_notice(cx, "start"))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .flex()
            .justify_center()
            .pt(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .rounded(px(24.0))
                    .bg(c(CARD))
                    .border_1()
                    .border_color(c(BORDER))
                    .overflow_hidden()
                    .child(art)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1().min_w(px(0.0))
                            .gap(px(16.0))
                            .p(px(36.0))
                            .child(label("OFFLINE · NO KEY · NO ACCOUNT"))
                            .child(
                                div()
                                    .text_size(px(54.0))
                                    .font_weight(FontWeight::BOLD)
                                    .line_height(px(58.0))
                                    .child("Noraway"),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .text_color(c(MUTED))
                                    .line_height(px(21.0))
                                    .child("Crosshair overlay, input speed, mouse tools, a game optimizer and handy game tools — in one small native Windows app."),
                            )
                            .child(welcome)
                            .child(div().flex().items_center().gap(px(10.0)).child(unlock).child(another))
                            .child(update_notice)
                            .child(admin_notice)
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(DIM))
                                    .child("Next time your name is ready; press Unlock & start again. No password, no account."),
                            ),
                    ),
            )
            .into_any_element()
    }
}
