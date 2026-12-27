//! Theme screen: 15 built-in UI colour styles, the two optional character
//! looks, a Custom style with six colour fields, and the UI animation switch.
//! The chosen style applies to every screen at once and is saved in the state
//! file. The default style stays Noraway dark.

use gpui::prelude::*;
use gpui::*;
use noraway_core::theme::{ThemeColors, ThemeStyle, normalize_hex};

use super::theme::*;
use super::widgets::*;
use super::{Field, FieldStyle, NorawayApp, SliderId, ThemeColorSlot};

fn hex_hsla(s: &str) -> Hsla {
    let h = normalize_hex(s).unwrap_or_else(|| "#000000".to_string());
    let v = u32::from_str_radix(&h[1..], 16).unwrap_or(0);
    rgb(v).into()
}

fn swatch(color: &str, size: f32) -> Div {
    div()
        .size(px(size))
        .rounded(px(4.))
        .bg(hex_hsla(color))
        .border_1()
        .border_color(ca(0x9c9da5, 0.35))
}

fn style_colors(style: ThemeStyle, custom: &noraway_core::theme::CustomColors) -> ThemeColors {
    if style == ThemeStyle::Custom {
        custom.colors()
    } else {
        style.built_in_colors()
    }
}

impl NorawayApp {
    pub fn appearance_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.state.theme.style;
        let custom = self.state.theme.custom.normalized();
        let animations = self.state.theme.animations;

        let mut grid = div().flex().flex_wrap().gap(px(10.));
        for style in ThemeStyle::ALL.into_iter().filter(|s| !s.is_character_look()) {
            let colors = style_colors(style, &custom);
            let active = current == style;
            grid = grid.child(
                div()
                    .id(SharedString::from(format!("style-{}", style.id())))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .w(px(252.))
                    .p(px(10.))
                    .rounded(px(12.))
                    .bg(if active { c(0x23242b) } else { c(INSET) })
                    .border_1()
                    .border_color(if active { c(ACCENT) } else { c(BORDER_SOFT) })
                    .cursor_pointer()
                    .hover(|s| s.border_color(c(ACCENT)))
                    .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        this.edit(cx, |s| s.theme.style = style);
                        this.toast(cx, format!("Style: {}.", style.name()));
                    }))
                    .child(
                        div()
                            .flex()
                            .gap(px(3.))
                            .flex_shrink_0()
                            .child(swatch(&colors.bg, 14.0))
                            .child(swatch(&colors.card, 14.0))
                            .child(swatch(&colors.accent, 14.0))
                            .child(swatch(&colors.accent2, 14.0)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(style.name()),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(c(DIM))
                                    .child(if active { "Active" } else if style == ThemeStyle::Custom { "Your six colours" } else { "Built in" }),
                            ),
                    ),
            );
        }

        // Optional character looks: two extra tiles next to the normal styles.
        // They are never the default and every screen works the same without them.
        let mut looks_row = div().flex().flex_row().gap(px(12.));
        for style in ThemeStyle::ALL.into_iter().filter(|s| s.is_character_look()) {
            let colors = style.built_in_colors();
            let active = current == style;
            let art = style.character_art().unwrap_or("");
            let fallback_bg = hex_hsla(&colors.bg);
            let fallback_border = hex_hsla(&colors.border);
            looks_row = looks_row.child(
                div()
                    .id(SharedString::from(format!("look-{}", style.id())))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.))
                    .flex_1()
                    .min_w(px(0.0))
                    .p(px(10.))
                    .rounded(px(14.))
                    .bg(if active { c(0x23242b) } else { c(INSET) })
                    .border_1()
                    .border_color(if active { c(ACCENT) } else { c(BORDER_SOFT) })
                    .cursor_pointer()
                    .hover(|s| s.border_color(c(ACCENT)))
                    .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        this.edit(cx, |s| s.theme.style = style);
                        this.toast(cx, format!("Look: {}.", style.name()));
                    }))
                    .child(
                        img(SharedString::from(format!("characters/{art}")))
                            .w(px(84.0))
                            .h(px(112.0))
                            .flex_shrink_0()
                            .rounded(px(10.0))
                            .object_fit(ObjectFit::Cover)
                            .with_fallback(move || {
                                div()
                                    .w(px(84.0))
                                    .h(px(112.0))
                                    .flex_shrink_0()
                                    .rounded(px(10.0))
                                    .bg(fallback_bg)
                                    .border_1()
                                    .border_color(fallback_border)
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::BOLD)
                                            .child(style.name()),
                                    )
                                    .child(badge(if active { "IN USE" } else { "CHARACTER LOOK" }, ACCENT)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(MUTED))
                                    .child(style.look_caption()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(swatch(&colors.bg, 14.0))
                                    .child(swatch(&colors.card, 14.0))
                                    .child(swatch(&colors.accent, 14.0))
                                    .child(swatch(&colors.accent2, 14.0))
                                    .child(
                                        div()
                                            .ml(px(4.0))
                                            .text_size(px(10.5))
                                            .text_color(c(DIM))
                                            .child(if active { "Active" } else { "Click to use" }),
                                    ),
                            ),
                    ),
            );
        }

        let see_slider = self.slider(cx, SliderId::SeeThrough, "Background see-through");
        let looks_card = card()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Character looks"))
                    .child(badge(
                        if current.is_character_look() { "IN USE" } else { "OPTIONAL" },
                        if current.is_character_look() { ACCENT } else { DIM },
                    )),
            )
            .child(muted("Two optional fun looks built from two characters. Each one sets the colours and accents and draws its character art as a soft background on every screen, plus the welcome and Hello screen. The default Noraway dark style stays the default, and every screen works the same without them."))
            .child(looks_row)
            .child(divider())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(14.0))
                    .child(boxed().w(px(300.0)).child(see_slider))
                    .child(
                        div()
                            .flex_1().min_w(px(0.0))
                            .text_size(px(11.5))
                            .text_color(c(MUTED))
                            .line_height(px(17.0))
                            .child("0% keeps cards, panels and bars solid, as today. Higher values let the character art show through them on every screen, including the start screen. Text stays solid, and a soft tint stays behind it so labels and controls stay easy to read."),
                    ),
            );

        // Custom colour fields: six hex values, cleaned on every change.
        let mut custom_rows = div().flex().flex_col().gap(px(9.));
        for (i, slot) in ThemeColorSlot::ALL.iter().enumerate() {
            let value = slot.get(&custom);
            let row = div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(swatch(&value, 22.0))
                .child(
                    div()
                        .w(px(110.))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(MUTED))
                        .child(slot.label()),
                )
                .child(div().flex_1().min_w(px(0.0)).child(self.field(cx, Field::ThemeColor(*slot), FieldStyle::Input, "#rrggbb")));
            custom_rows = custom_rows.child(row);
            let _ = i;
        }

        let preview = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(14.))
            .rounded(px(14.))
            .bg(hex_hsla(&custom.card))
            .border_1()
            .border_color(hex_hsla(&custom.border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(hex_hsla(&custom.text))
                            .child("Custom preview"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(hex_hsla(&custom.accent2))
                            .child("Accent 2"),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(hex_hsla(&custom.colors().muted))
                    .child("Muted text and borders follow the six colours you pick."),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(6.))
                            .rounded(px(999.))
                            .bg(hex_hsla(&custom.accent))
                            .text_color(hex_hsla(&noraway_core::theme::ink_for(&custom.accent)))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .child("Primary button"),
                    )
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(6.))
                            .rounded(px(999.))
                            .border_1()
                            .border_color(hex_hsla(&custom.border))
                            .text_color(hex_hsla(&custom.text))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .child("Ghost button"),
                    ),
            );

        let custom_card = card()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Custom colours"))
                    .child(badge(
                        if current == ThemeStyle::Custom { "IN USE" } else { "PICK A COLOUR TO USE IT" },
                        0x9c9da5,
                    )),
            )
            .child(muted("Click a colour value, type six hex digits (for example ff5fa2) and press Enter. The first edit switches the UI to Custom, so you see the change at once."))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(18.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.0)).child(custom_rows))
                    .child(div().w(px(300.)).flex_shrink_0().child(preview)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        btn_ghost("theme-custom-reset", "Reset custom colours").on_click(cx.listener(
                            |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                this.edit(cx, |s| {
                                    s.theme.custom = noraway_core::theme::CustomColors::default();
                                });
                                this.toast(cx, "Custom colours reset.");
                            },
                        )),
                    )
                    .when(current != ThemeStyle::Custom, |d| {
                        d.child(
                            btn_primary("theme-use-custom", "Use Custom").on_click(cx.listener(
                                |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                    this.edit(cx, |s| s.theme.style = ThemeStyle::Custom);
                                    this.toast(cx, "Style: Custom.");
                                },
                            )),
                        )
                    }),
            );

        let anim_card = card()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Animations"))
                    .child(badge(if animations { "ON" } else { "OFF" }, if animations { GOOD } else { DIM })),
            )
            .child(
                toggle(
                    "theme-anim",
                    "UI animations",
                    Some("Page slide and fade, logo entrance, switch slide and the toast pill. Only opacity and position change.".into()),
                    animations,
                )
                .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let on = !this.state.theme.animations;
                    this.edit(cx, |s| s.theme.animations = on);
                    this.toast(cx, if on { "UI animations are on." } else { "UI animations are off." });
                })),
            )
            .child(muted("GPUI also turns animations off by itself when Windows asks for reduced motion. The crosshair overlay itself never moves: it is a still picture in its own window."));

        div()
            .flex()
            .flex_col()
            .child(page_head(
                "APPEARANCE",
                "Theme",
                "Pick one of 15 colour styles, one of the two optional character looks, or make your own. The style applies to every screen at once and is saved in the state file, so it comes back after a restart.",
            ))
            .child(
                card()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(h2("UI colour style"))
                            .child(badge(current.name().to_uppercase(), ACCENT)),
                    )
                    .child(muted("Each style sets the background, cards, accent, accent 2, text, muted text, borders and glow."))
                    .child(grid),
            )
            .child(looks_card)
            .child(custom_card)
            .child(anim_card)
            .into_any_element()
    }
}

/// Pair a `ThemeColorSlot` with a saved value for the fields above.
impl ThemeColorSlot {
    pub fn get(self, c: &noraway_core::theme::CustomColors) -> String {
        match self {
            ThemeColorSlot::Bg => c.bg.clone(),
            ThemeColorSlot::Card => c.card.clone(),
            ThemeColorSlot::Accent => c.accent.clone(),
            ThemeColorSlot::Accent2 => c.accent2.clone(),
            ThemeColorSlot::Text => c.text.clone(),
            ThemeColorSlot::Border => c.border.clone(),
        }
    }

    pub fn set(self, c: &mut noraway_core::theme::CustomColors, value: String) {
        match self {
            ThemeColorSlot::Bg => c.bg = value,
            ThemeColorSlot::Card => c.card = value,
            ThemeColorSlot::Accent => c.accent = value,
            ThemeColorSlot::Accent2 => c.accent2 = value,
            ThemeColorSlot::Text => c.text = value,
            ThemeColorSlot::Border => c.border = value,
        }
    }
}

#[allow(dead_code)]
fn _field_style_used() -> FieldStyle {
    FieldStyle::Input
}
