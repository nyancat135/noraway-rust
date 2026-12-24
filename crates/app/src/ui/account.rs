//! Name card on the Theme tab (the PC settings tab): change the name or log
//! out to the welcome screen. The name is local only.

use gpui::prelude::*;
use gpui::*;

use super::theme::*;
use super::widgets::*;
use super::{Field, FieldStyle, NorawayApp};

impl NorawayApp {
    /// Name card: the typed name is saved with Save name. Log out locks the app
    /// and shows the name screen again. Empty names are refused with a hint.
    pub fn account_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        card()
            .mb(px(16.0))
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Your name"))
                    .child(badge("LOCAL ONLY", ACCENT)),
            )
            .child(muted("Noraway asks for your name when it opens. Change it here, or log out to go back to the name screen. The name stays in the state file on this PC only."))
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
                                .child("Enter a name first. It cannot be empty."),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(btn_primary("name-save", "Save name").on_click(cx.listener(
                        |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            if this.save_account_name(cx) {
                                this.toast(cx, format!("Name saved: {}.", this.state.profile_name));
                            }
                        },
                    )))
                    .child(btn_ghost("logout-btn", "Log out").on_click(cx.listener(
                        |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            this.logout_account(cx);
                        },
                    ))),
            )
            .child(div().text_size(px(11.0)).text_color(c(DIM)).child("Log out locks the app and shows the name screen again. Your saved crosshair and other settings stay as they are."))
            .into_any_element()
    }
}
