//! Small building blocks shared by the screens: cards, labels, buttons,
//! switches, segmented controls and badges.

use gpui::prelude::*;
use gpui::*;

use super::theme::*;

/// A content card.
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .bg(c(CARD))
        .border_1()
        .border_color(c(BORDER))
        .rounded(px(RADIUS))
        .p(px(22.))
}

/// A nested box on a card.
pub fn boxed() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .bg(c(INSET))
        .border_1()
        .border_color(c(BORDER_SOFT))
        .rounded(px(12.))
        .p(px(12.))
}

/// Small uppercase label.
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(c(MUTED))
        .child(text.into())
}

/// Section label with an optional right-hand note.
pub fn section(text: &str, right: Option<String>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .mt(px(16.))
        .mb(px(9.))
        .child(label(text.to_uppercase()))
        .when_some(right, |d, r| {
            d.child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(DIM))
                    .child(r),
            )
        })
}

pub fn h1(text: impl Into<SharedString>) -> Div {
    div().text_size(px(30.)).font_weight(FontWeight::BOLD).child(text.into())
}

pub fn h2(text: impl Into<SharedString>) -> Div {
    div().text_size(px(19.)).font_weight(FontWeight::BOLD).child(text.into())
}

pub fn muted(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.5))
        .text_color(c(MUTED))
        .line_height(px(18.))
        .child(text.into())
}

/// Page heading: kicker, title and a short explanation.
pub fn page_head(kicker: &str, title: &str, sub: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .mb(px(16.))
        .child(label(kicker.to_uppercase()))
        .child(h1(title))
        .child(muted(sub))
}

pub fn divider() -> Div {
    div().h(px(1.)).w_full().bg(c(BORDER_SOFT)).my(px(14.))
}

fn button_base(id: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(999.))
        .border_1()
        .text_size(px(12.5))
        .font_weight(FontWeight::BOLD)
        .cursor_pointer()
        .whitespace_nowrap()
}

/// White pill button (main action).
pub fn btn_primary(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id)
        .px(px(17.))
        .py(px(8.))
        .bg(c(ACCENT))
        .text_color(c(ACCENT_INK))
        .border_color(c(ACCENT))
        .hover(|s| s.bg(c(0xffffff)))
        .child(text.into())
}

/// Dark pill button with a border (secondary action).
pub fn btn_ghost(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id)
        .px(px(17.))
        .py(px(8.))
        .bg(clear())
        .text_color(c(TEXT))
        .border_color(c(GHOST_BORDER))
        .hover(|s| s.bg(c(HOVER)))
        .child(text.into())
}

/// Small pill button.
pub fn btn_small(id: impl Into<SharedString>, text: impl Into<SharedString>, ghost: bool) -> Stateful<Div> {
    let base = button_base(id).px(px(11.)).py(px(5.)).text_size(px(11.5));
    if ghost {
        base.bg(clear())
            .text_color(c(TEXT))
            .border_color(c(GHOST_BORDER))
            .hover(|s| s.bg(c(HOVER)))
            .child(text.into())
    } else {
        base.bg(c(ACCENT))
            .text_color(c(ACCENT_INK))
            .border_color(c(ACCENT))
            .hover(|s| s.bg(c(0xffffff)))
            .child(text.into())
    }
}

/// The little switch graphic. The click handler lives on the row around it.
pub fn switch(on: bool) -> Div {
    div()
        .relative()
        .w(px(40.))
        .h(px(22.))
        .flex_shrink_0()
        .rounded(px(999.))
        .border_1()
        .border_color(if on { c(ACCENT) } else { c(0x33343b) })
        .bg(if on { c(ACCENT) } else { c(0x24252b) })
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(if on { 20. } else { 2. }))
                .size(px(16.))
                .rounded(px(999.))
                .bg(if on { c(ACCENT_INK) } else { c(0x8b8c95) }),
        )
}

/// A row with text on the left and a switch on the right. Add `.on_click(...)` to the result.
pub fn toggle(id: impl Into<SharedString>, title: impl Into<SharedString>, hint: Option<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_between()
        .gap(px(14.))
        .cursor_pointer()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .flex_1().min_w(px(0.0))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.into()),
                )
                .when_some(hint, |d, h| {
                    d.child(div().text_size(px(11.5)).text_color(c(DIM)).line_height(px(16.)).child(h))
                }),
        )
        .child(switch(on))
}

/// Rounded segmented-control container.
pub fn seg_group() -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(999.))
        .bg(c(INSET))
        .border_1()
        .border_color(c(BORDER_SOFT))
}

/// One item inside a segmented control. Add `.on_click(...)` to the result.
pub fn seg_item(id: impl Into<SharedString>, text: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .px(px(13.))
        .py(px(6.))
        .rounded(px(999.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .whitespace_nowrap()
        .when(active, |d| d.bg(c(ACCENT)).text_color(c(ACCENT_INK)))
        .when(!active, |d| {
            d.text_color(c(MUTED))
                .hover(|s| s.bg(c(HOVER)).text_color(c(TEXT)))
        })
        .child(text.into())
}

/// Small pill badge, tinted with the given colour.
pub fn badge(text: impl Into<SharedString>, color_hex: u32) -> Div {
    div()
        .flex()
        .items_center()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(999.))
        .bg(ca(color_hex, 0.14))
        .border_1()
        .border_color(ca(color_hex, 0.28))
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(c(color_hex))
        .child(text.into())
}

/// Small neutral chip (key name, trigger name, ...).
pub fn chip(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(999.))
        .bg(c(0x1e1f24))
        .border_1()
        .border_color(c(BORDER))
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(c(MUTED))
        .whitespace_nowrap()
        .child(text.into())
}

/// Small status dot.
pub fn dot(color_hex: u32, size: f32) -> Div {
    div().size(px(size)).rounded(px(999.)).bg(c(color_hex)).flex_shrink_0()
}

/// A soft tinted notice box.
pub fn note_box(text: impl Into<SharedString>, tone: u32) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .items_start()
        .p(px(12.))
        .rounded(px(12.))
        .bg(ca(tone, 0.08))
        .border_1()
        .border_color(ca(tone, 0.22))
        .text_size(px(12.))
        .text_color(c(MUTED))
        .line_height(px(18.))
        .child(div().mt(px(6.)).child(dot(tone, 6.)))
        .child(div().flex_1().min_w(px(0.0)).child(text.into()))
}

/// Key-value row used on info cards.
pub fn info_row(key: &str, value: impl Into<SharedString>, tone: Option<u32>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .py(px(5.))
        .child(div().text_size(px(12.)).text_color(c(MUTED)).child(key.to_string()))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .when_some(tone, |d, t| d.text_color(c(t)))
                .when(tone.is_none(), |d| d.text_color(c(TEXT)))
                .child(value.into()),
        )
}

/// Bar sparkline of the last samples (oldest on the left, newest on the right).
pub fn sparkline(data: &[f32], color_hex: u32) -> AnyElement {
    sparkline_with(data, color_hex, 90)
}

/// Bar sparkline with a fixed number of slots, so a 60-second window fits in one screen.
pub fn sparkline_with(data: &[f32], color_hex: u32, slots: usize) -> AnyElement {
    let samples: Vec<f32> = data.to_vec();
    let max = samples.iter().cloned().fold(0.0f32, f32::max).max(10.0);
    let n = slots.max(1) as f32;
    div()
        .h(px(58.))
        .w_full()
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _, window, _cx| {
                    let w = bounds.size.width.as_f32();
                    let h = bounds.size.height.as_f32();
                    let slot = w / n;
                    // baseline
                    window.paint_quad(fill(
                        Bounds::new(
                            point(bounds.origin.x, bounds.origin.y + px(h - 1.0)),
                            size(px(w), px(1.0)),
                        ),
                        c(0x23242a),
                    ));
                    let len = samples.len();
                    for (i, v) in samples.iter().enumerate() {
                        let bh = ((*v / max).clamp(0.0, 1.0) * (h - 4.0)).max(1.5);
                        let x = bounds.origin.x + px(w - (len - i) as f32 * slot);
                        let top = bounds.origin.y + px(h - bh);
                        window.paint_quad(fill(
                            Bounds::new(point(x, top), size(px((slot - 1.5).max(1.0)), px(bh))),
                            c(color_hex),
                        ));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Quadratic ease-out: fast start, soft land. Used by the toast pill.
pub fn ease_out_quad(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}
