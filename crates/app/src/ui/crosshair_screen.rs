//! Crosshair screen: live preview, 70 presets, full custom editor with a live
//! preview (game scene / dark / bright) and the overlay switch.

use gpui::prelude::*;
use gpui::*;
use noraway_core::crosshair::{
    CROSSHAIR_COLORS, CROSSHAIR_SHAPES, CROSSHAIR_SIZES, Prim, active_crosshair_config, build_presets,
    build_prims, crosshair_preset, hex_to_rgb, is_hex_color, outline_color_for, shape_label,
};
use noraway_core::types::*;

use super::theme::*;
use super::widgets::*;
use super::{Field, FieldStyle, NorawayApp, SliderId};

fn crosshair_color(hex: &str, alpha: f32) -> Hsla {
    let (r, g, b) = hex_to_rgb(hex);
    let mut h: Hsla = rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32).into();
    h.a = alpha.clamp(0.0, 1.0);
    h
}

fn paint_circle(window: &mut Window, cx: f32, cy: f32, r: f32, width: Option<f32>, color: Hsla) {
    if r <= 0.1 {
        return;
    }
    match width {
        Some(w) => {
            let mut pb = PathBuilder::stroke(px(w.max(0.6)));
            pb.move_to(point(px(cx + r), px(cy)));
            pb.arc_to(point(px(r), px(r)), px(0.0), false, true, point(px(cx - r), px(cy)));
            pb.arc_to(point(px(r), px(r)), px(0.0), false, true, point(px(cx + r), px(cy)));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        None => {
            let mut pb = PathBuilder::fill();
            pb.move_to(point(px(cx + r), px(cy)));
            pb.arc_to(point(px(r), px(r)), px(0.0), false, true, point(px(cx - r), px(cy)));
            pb.arc_to(point(px(r), px(r)), px(0.0), false, true, point(px(cx + r), px(cy)));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
    }
}

/// Draw a crosshair in the same units as the overlay raster (1 px = 1 unit at 400 px box).
fn paint_crosshair(window: &mut Window, cfg: &CrosshairConfig, unit: f32, ox: f32, oy: f32) {
    let built = build_prims(cfg);
    let rot = (cfg.rotation + built.extra_rotation).to_radians();
    let (cos, sin) = (rot.cos(), rot.sin());
    let color_hex = if is_hex_color(&cfg.color) { cfg.color.clone() } else { "#ffffff".to_string() };
    let opacity = cfg.opacity.clamp(0.0, 1.0);
    let main_stroke = crosshair_color(&color_hex, opacity);
    let main_dot = crosshair_color(&color_hex, opacity * cfg.dot_opacity.clamp(0.0, 1.0));
    let outline = crosshair_color(outline_color_for(&color_hex), opacity * cfg.outline_opacity.clamp(0.0, 1.0));
    let s = unit * cfg.scale.max(0.1);
    let map = |x: f32, y: f32| -> Point<Pixels> {
        let rx = x * s;
        let ry = y * s;
        point(px(ox + rx * cos - ry * sin), px(oy + rx * sin + ry * cos))
    };
    let sw = cfg.thickness.max(0.5) * s;
    let ot = if cfg.outline { cfg.outline_thickness.max(0.0) * s } else { 0.0 };

    // Each pass: extra width, colour for lines and colour for dots. Outline
    // goes down first, then the main lines, then the center dot, so each part
    // follows its own opacity slider.
    let mut passes: Vec<(f32, Hsla, Hsla)> = Vec::new();
    if ot > 0.0 {
        passes.push((2.0 * ot, outline, outline));
    }
    passes.push((0.0, main_stroke, main_dot));

    for (extra, stroke_color, dot_color) in passes {
        let width = (sw + extra).max(0.7);
        for prim in &built.strokes {
            match prim {
                Prim::Line { x1, y1, x2, y2 } => {
                    let mut pb = PathBuilder::stroke(px(width));
                    pb.move_to(map(*x1, *y1));
                    pb.line_to(map(*x2, *y2));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, stroke_color);
                    }
                }
                Prim::Polyline(points) | Prim::Polygon(points) => {
                    if points.is_empty() {
                        continue;
                    }
                    let mut pb = PathBuilder::stroke(px(width));
                    pb.move_to(map(points[0].0, points[0].1));
                    for p in points.iter().skip(1) {
                        pb.line_to(map(p.0, p.1));
                    }
                    if matches!(prim, Prim::Polygon(_)) {
                        pb.close();
                    }
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, stroke_color);
                    }
                }
                Prim::Ring { r } => {
                    paint_circle(window, ox, oy, r * s, Some(width), stroke_color);
                }
                Prim::Dot { .. } => {}
            }
        }
        for prim in &built.dots {
            if let Prim::Dot { r } = prim {
                paint_circle(window, ox, oy, r * s + extra / 2.0, None, dot_color);
            }
        }
    }
}

fn quad(window: &mut Window, x: f32, y: f32, w: f32, h: f32, hex: u32) {
    window.paint_quad(fill(Bounds::new(point(px(x), px(y)), size(px(w), px(h))), c(hex)));
}

fn poly(window: &mut Window, pts: &[(f32, f32)], hex: u32) {
    let mut pb = PathBuilder::fill();
    let pixels: Vec<Point<Pixels>> = pts.iter().map(|(x, y)| point(px(*x), px(*y))).collect();
    pb.add_polygon(&pixels, true);
    if let Ok(path) = pb.build() {
        window.paint_path(path, c(hex));
    }
}

/// A simple corridor scene so the preview looks like a game.
fn paint_scene(window: &mut Window, b: Bounds<Pixels>) {
    let x = b.origin.x.as_f32();
    let y = b.origin.y.as_f32();
    let w = b.size.width.as_f32();
    let h = b.size.height.as_f32();
    quad(window, x, y, w, h, 0x151a24);
    // ceiling
    poly(
        window,
        &[(x, y), (x + w, y), (x + w * 0.66, y + h * 0.38), (x + w * 0.34, y + h * 0.38)],
        0x10141c,
    );
    // left wall
    poly(
        window,
        &[(x, y), (x + w * 0.34, y + h * 0.38), (x + w * 0.34, y + h * 0.58), (x, y + h)],
        0x2a3140,
    );
    // right wall
    poly(
        window,
        &[(x + w, y), (x + w, y + h), (x + w * 0.66, y + h * 0.58), (x + w * 0.66, y + h * 0.38)],
        0x232a37,
    );
    // floor
    poly(
        window,
        &[(x, y + h), (x + w * 0.34, y + h * 0.58), (x + w * 0.66, y + h * 0.58), (x + w, y + h)],
        0x1c222d,
    );
    // far opening (a bright doorway)
    quad(window, x + w * 0.34, y + h * 0.38, w * 0.32, h * 0.20, 0x3d5170);
    quad(window, x + w * 0.39, y + h * 0.40, w * 0.22, h * 0.17, 0x5a7aa6);
    // corridor floor lines
    quad(window, x + w * 0.34, y + h * 0.58, w * 0.32, 1.5, 0x0e1118);
    // a small box on the floor for depth
    quad(window, x + w * 0.47, y + h * 0.64, w * 0.06, h * 0.10, 0x2c3342);
    quad(window, x + w * 0.47, y + h * 0.64, w * 0.06, 3.0, 0x3a4356);
}

impl NorawayApp {
    pub fn effective_crosshair(&self) -> CrosshairConfig {
        active_crosshair_config(&self.state.crosshair)
    }

    pub fn edit_custom(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut CrosshairConfig)) {
        let current = self.effective_crosshair();
        self.edit(cx, |s| {
            if s.crosshair.selected_id != noraway_core::crosshair::CUSTOM_CROSSHAIR_ID {
                s.crosshair.custom = current;
                s.crosshair.selected_id = noraway_core::crosshair::CUSTOM_CROSSHAIR_ID.to_string();
            }
            f(&mut s.crosshair.custom);
        });
    }

    fn thumb_canvas(cfg: &CrosshairConfig, scale: f32) -> AnyElement {
        let cfg = cfg.clone();
        div()
            .size(px(54.0))
            .rounded(px(9.0))
            .bg(linear_gradient(
                160.0,
                linear_color_stop(c(0x1a1b1f), 0.0),
                linear_color_stop(c(0x0b0b0d), 1.0),
            ))
            .border_1()
            .border_color(c(0x23242a))
            .child(
                canvas(
                    |_b, _w, _c| {},
                    move |bounds, _, window, _cx| {
                        let cx = bounds.origin.x.as_f32() + bounds.size.width.as_f32() / 2.0;
                        let cy = bounds.origin.y.as_f32() + bounds.size.height.as_f32() / 2.0;
                        paint_crosshair(window, &cfg, scale, cx, cy);
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }

    pub fn crosshair_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let xh = self.state.crosshair.clone();
        let custom = xh.selected_id == noraway_core::crosshair::CUSTOM_CROSSHAIR_ID;
        let active_preset = if custom { None } else { crosshair_preset(&xh.selected_id) };
        let cfg = self.effective_crosshair();
        let preview = xh.preview;
        let presets = build_presets();
        let shape_now = shape_label(cfg.shape);
        // A center dot is its own part when the shape has lines or a ring too.
        let has_separate_dot = cfg.shape == CrosshairShape::CircleDot || (cfg.dot && cfg.shape != CrosshairShape::Dot);

        // ===== preview card =====
        let mut mode_seg = seg_group();
        for mode in CrosshairPreviewMode::ALL {
            mode_seg = mode_seg.child(seg_item(format!("xh-mode-{}", mode.label()), mode.label(), preview == mode).on_click(
                cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.edit(cx, |s| s.crosshair.preview = mode);
                }),
            ));
        }
        let cfg_stage = cfg.clone();
        let stage_bg: AnyElement = match preview {
            CrosshairPreviewMode::Game => canvas(
                |_b, _w, _c| {},
                move |bounds, _, window, _cx| {
                    paint_scene(window, bounds);
                    let cx = bounds.origin.x.as_f32() + bounds.size.width.as_f32() / 2.0;
                    let cy = bounds.origin.y.as_f32() + bounds.size.height.as_f32() * 0.45;
                    paint_crosshair(window, &cfg_stage, 0.65, cx, cy);
                },
            )
            .size_full()
            .into_any_element(),
            CrosshairPreviewMode::Dark => div()
                .size_full()
                .bg(c(0x08080a))
                .child(
                    canvas(
                        |_b, _w, _c| {},
                        move |bounds, _, window, _cx| {
                            let cx = bounds.origin.x.as_f32() + bounds.size.width.as_f32() / 2.0;
                            let cy = bounds.origin.y.as_f32() + bounds.size.height.as_f32() / 2.0;
                            paint_crosshair(window, &cfg_stage, 0.65, cx, cy);
                        },
                    )
                    .size_full(),
                )
                .into_any_element(),
            CrosshairPreviewMode::Bright => div()
                .size_full()
                .bg(c(0xe9ebef))
                .child(
                    canvas(
                        |_b, _w, _c| {},
                        move |bounds, _, window, _cx| {
                            let cx = bounds.origin.x.as_f32() + bounds.size.width.as_f32() / 2.0;
                            let cy = bounds.origin.y.as_f32() + bounds.size.height.as_f32() / 2.0;
                            paint_crosshair(window, &cfg_stage, 0.65, cx, cy);
                        },
                    )
                    .size_full(),
                )
                .into_any_element(),
        };
        let tag_text = match preview {
            CrosshairPreviewMode::Game => "Game scene · corridor preview",
            CrosshairPreviewMode::Dark => "Dark background",
            CrosshairPreviewMode::Bright => "Bright background",
        };
        let tag_color: Hsla = if preview == CrosshairPreviewMode::Bright { rgb(0x0d0d0f).into() } else { c(TEXT) };
        let stage = div()
            .relative()
            .w_full()
            .h(px(330.0))
            .rounded(px(16.0))
            .overflow_hidden()
            .border_1()
            .border_color(c(BORDER))
            .bg(c(INSET))
            .child(stage_bg)
            .child(
                div()
                    .absolute()
                    .left(px(12.0))
                    .bottom(px(12.0))
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(999.0))
                    .bg(ca(if preview == CrosshairPreviewMode::Bright { 0xfffffff0 } else { 0x0d0d0fcc }, 0.85))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(tag_color)
                    .child(tag_text),
            );

        let preset_name = active_preset.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "Custom crosshair".to_string());
        let caption = div()
            .mt(px(10.0))
            .text_size(px(11.5))
            .text_color(c(DIM))
            .line_height(px(17.0))
            .child(format!(
                "Live preview of {preset_name}. Pick a preset or change any value and the preview updates at once. Switch between the game scene, a dark background and a bright background to judge the crosshair. The outline flips to the opposite tone so it stays visible on dark and bright areas."
            ));

        let enabled = xh.enabled;
        let overlay_ok = crate::platform::overlay_supported();
        let xh_hint = if overlay_ok {
            "Always-on-top, transparent and click-through window in the center of the chosen screen (the primary screen by default). It stays visible while you play in windowed or borderless mode."
        } else {
            "The live overlay over other apps is in the Windows build and the Android app. This Linux build shows the preview only."
        };
        let xh_toggle = toggle(
            "xh-enabled",
            "Show crosshair over other windows",
            Some(xh_hint.into()),
            enabled,
        )
        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            if !crate::platform::overlay_supported() {
                this.toast(cx, "The live overlay over other apps needs Windows or the Android app. This Linux build shows the preview only.");
                return;
            }
            this.edit(cx, |s| s.crosshair.enabled = !s.crosshair.enabled);
            let on = this.state.crosshair.enabled;
            this.toast(cx, if on { "Crosshair overlay is on." } else { "Crosshair overlay is off." });
        }));
        // Overlay monitor and show/hide key: useful while a game has focus.
        let monitors = crate::platform::monitor_count().max(1);
        let monitor_now = xh.overlay_monitor;
        let mut monitor_row = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0));
        for i in 0..monitors.min(16) {
            let active = monitor_now == i as u32;
            let label = if i == 0 { format!("Monitor {} (primary)", i + 1) } else { format!("Monitor {}", i + 1) };
            monitor_row = monitor_row.child(
                btn_small(format!("xh-monitor-{i}"), label, !active).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.edit(cx, |s| s.crosshair.overlay_monitor = i as u32);
                    this.toast(cx, format!("Crosshair overlay moved to monitor {}.", i + 1));
                })),
            );
        }
        let key_now = xh.overlay_hotkey.clone();
        let mut hotkey_row = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0));
        hotkey_row = hotkey_row.child(
            btn_small("xh-key-off", "Off", !key_now.is_empty()).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.edit(cx, |s| s.crosshair.overlay_hotkey.clear());
                this.toast(cx, "Overlay key is off. Use the switch above to show or hide the crosshair.");
            })),
        );
        for key in noraway_core::keymap::OVERLAY_KEY_CHOICES {
            let active = key_now == *key;
            let key_owned = key.to_string();
            hotkey_row = hotkey_row.child(
                btn_small(format!("xh-key-{key}"), *key, !active).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let key_owned = key_owned.clone();
                    this.edit(cx, |s| s.crosshair.overlay_hotkey = key_owned.clone());
                    this.toast(cx, format!("{key_owned} hides and shows the crosshair overlay."));
                })),
            );
        }
        let hotkey_line = if key_now.is_empty() {
            "No overlay key. Pick one to hide or show the crosshair without leaving the game.".to_string()
        } else {
            format!("Press {key_now} in any window to hide or show the crosshair, also while a game has focus. The switch above and the saved setting change with it. Windows only. Change the key here or in the Hotkey cheat sheet on the Tools tab.")
        };
        let toggle_box = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .mt(px(12.0))
            .p(px(14.0))
            .rounded(px(12.0))
            .bg(c(INSET))
            .border_1()
            .border_color(c(BORDER_SOFT))
            .child(xh_toggle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(badge(if enabled { "Overlay ON" } else { "Overlay OFF" }, if enabled { GOOD } else { DIM }))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(MUTED))
                            .child(format!("{} · {} · {}%", cfg.shape_label(), cfg.color.to_uppercase(), (cfg.opacity * 100.0).round() as i64)),
                    ),
            )
            .when(overlay_ok, |d| {
                d.child(divider())
                    .child(div().flex().flex_col().gap(px(5.0)).child(label("OVERLAY MONITOR")).child(monitor_row))
                    .child(div().flex().flex_col().gap(px(5.0)).child(label("HIDE / SHOW KEY IN GAME")).child(hotkey_row))
                    .child(div().text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(hotkey_line))
            });
        let ban_note = note_box(
            "Ban risk — read this: a crosshair overlay can break the rules of competitive games and can lead to a ban. No app can promise that an overlay is undetectable. Anti-cheat software may still detect or block it, and games in exclusive fullscreen can cover it (use windowed or borderless mode). Noraway only draws a picture in its own transparent window above the screen. Use it at your own risk.",
            WARN,
        );

        let preview_card = card().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(h2("Crosshair"))
                .child(mode_seg),
        ).child(div().mt(px(12.0)).child(stage)).child(caption).child(toggle_box).child(div().mt(px(12.0)).child(ban_note));

        // ===== presets card =====
        let custom_id = noraway_core::crosshair::CUSTOM_CROSSHAIR_ID.to_string();
        let custom_tile = div()
            .id("xh-tile-custom")
            .flex()
            .flex_col()
            .items_center()
            .gap(px(5.0))
            .p(px(6.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(if custom { c(ACCENT) } else { ca(ACCENT, 0.0) })
            .bg(if custom { c(0x23242b) } else { ca(ACCENT, 0.0) })
            .cursor_pointer()
            .hover(|s| s.bg(c(HOVER)))
            .on_click(cx.listener({
                let cid = custom_id.clone();
                move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let cid = cid.clone();
                    this.edit(cx, move |s| s.crosshair.selected_id = cid);
                }
            }))
            .child(
                div()
                    .size(px(54.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(9.0))
                    .bg(c(0x131418))
                    .border_1()
                    .border_color(c(0x23242a))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(if custom { ACCENT } else { MUTED }))
                    .child("Custom"),
            )
            .child(div().w(px(82.0)).text_center().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).truncate().child("Custom"));
        let mut tiles = div().flex().flex_row().flex_wrap().gap(px(6.0)).mt(px(12.0)).child(custom_tile);
        for p in &presets {
            let active = xh.selected_id == p.id;
            let pid = p.id.clone();
            let pname = p.name.clone();
            let thumb = Self::thumb_canvas(&p.config, 54.0 / 130.0);
            tiles = tiles.child(
                div()
                    .id(format!("xh-tile-{}", p.id))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.0))
                    .p(px(6.0))
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(if active { c(ACCENT) } else { ca(ACCENT, 0.0) })
                    .bg(if active { c(0x23242b) } else { ca(ACCENT, 0.0) })
                    .cursor_pointer()
                    .hover(|s| s.bg(c(HOVER)))
                    .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let pid = pid.clone();
                        let pname = pname.clone();
                        this.edit(cx, move |s| s.crosshair.selected_id = pid);
                        this.toast(cx, format!("{pname} selected."));
                    }))
                    .child(thumb)
                    .child(
                        div()
                            .w(px(82.0))
                            .text_center()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(!active, |d| d.text_color(c(MUTED)))
                            .truncate()
                            .child(p.name.clone()),
                    ),
            );
        }
        let presets_card = card().mt(px(16.0)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(h2("Presets"))
                .child(badge(format!("{} ready-made", presets.len()), MUTED)),
        ).child(
            div()
                .mt(px(6.0))
                .text_size(px(11.5))
                .text_color(c(DIM))
                .line_height(px(17.0))
                .child("Click a preset to use it at once. Shapes: dot, plus, cross, T-shape, circle, circle with dot, chevron, brackets, triangle and X — in white, black, green, red, cyan, yellow and pink, small to large, with an outline that works on dark and bright scenes."),
        ).child(tiles);

        // ===== gallery card =====
        let gallery_items = noraway_core::gallery::build_gallery();
        let mut gallery_tiles = div().flex().flex_row().flex_wrap().gap(px(6.0)).mt(px(12.0));
        for g in &gallery_items {
            let active = custom && xh.custom == g.config;
            let gname = g.name.clone();
            let gcfg = g.config.clone();
            let thumb = Self::thumb_canvas(&g.config, 54.0 / 130.0);
            gallery_tiles = gallery_tiles.child(
                div()
                    .id(format!("xh-gallery-{}", g.id))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.0))
                    .p(px(6.0))
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(if active { c(ACCENT) } else { ca(ACCENT, 0.0) })
                    .bg(if active { c(0x23242b) } else { ca(ACCENT, 0.0) })
                    .cursor_pointer()
                    .hover(|s| s.bg(c(HOVER)))
                    .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let gcfg = gcfg.clone();
                        let gname = gname.clone();
                        this.edit(cx, move |s| {
                            s.crosshair.custom = gcfg;
                            s.crosshair.selected_id = noraway_core::crosshair::CUSTOM_CROSSHAIR_ID.to_string();
                        });
                        this.toast(cx, format!("Gallery: {gname} loaded in the editor and on the live crosshair."));
                    }))
                    .child(thumb)
                    .child(
                        div()
                            .w(px(82.0))
                            .text_center()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(!active, |d| d.text_color(c(MUTED)))
                            .truncate()
                            .child(g.name.clone()),
                    ),
            );
        }
        let gallery_card = card().mt(px(16.0)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(h2("Gallery"))
                .child(badge(format!("{} READY-MADE", gallery_items.len()), ACCENT)),
        ).child(
            div()
                .mt(px(6.0))
                .text_size(px(11.5))
                .text_color(c(DIM))
                .line_height(px(17.0))
                .child("Twelve ready-made crosshairs with a small picture preview of each. One click puts the crosshair in your custom editor and on the live crosshair (preview and overlay). They use the existing shapes, colours and the whole-crosshair Opacity slider; the faded ones show it at work."),
        ).child(gallery_tiles);

        // ===== custom editor card =====
        let copy_row: AnyElement = if !custom {
            let pid = active_preset.as_ref().map(|p| p.id.clone()).unwrap_or_default();
            let pname = active_preset.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "preset".to_string());
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .mt(px(10.0))
                .child(
                    div()
                        .flex_1().min_w(px(0.0))
                        .text_size(px(11.5))
                        .text_color(c(MUTED))
                        .line_height(px(16.0))
                        .child(format!("You are using {pname}. Change any value below to make a custom copy, or copy it first.")),
                )
                .child(btn_small("xh-copy-preset", "Copy to custom", false).flex_shrink_0().on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let pid = pid.clone();
                    let pname = pname.clone();
                    this.edit_custom(cx, |_| {});
                    let _ = pid;
                    this.toast(cx, format!("{pname} copied to your custom crosshair."));
                })))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .mt(px(10.0))
                .child(
                    div()
                        .flex_1().min_w(px(0.0))
                        .text_size(px(11.5))
                        .text_color(c(MUTED))
                        .child("Your own values are saved automatically and used by the overlay."),
                )
                .child(btn_small("xh-reset-custom", "Reset values", true).flex_shrink_0().on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let base = crosshair_preset("ch-dot-white").map(|p| p.config).unwrap_or_else(noraway_core::crosshair::default_custom_crosshair);
                    this.edit(cx, move |s| {
                        s.crosshair.custom = base;
                        s.crosshair.selected_id = noraway_core::crosshair::CUSTOM_CROSSHAIR_ID.to_string();
                    });
                    this.toast(cx, "Custom crosshair reset to the Dot White preset values.");
                })))
                .into_any_element()
        };

        let mut shape_grid = div().flex().flex_row().flex_wrap().gap(px(6.0));
        for (shape, s_label) in CROSSHAIR_SHAPES {
            let active = cfg.shape == shape;
            shape_grid = shape_grid.child(
                btn_small(format!("xh-shape-{}", shape_id_local(shape)), s_label, !active).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.edit_custom(cx, |cfg| cfg.shape = shape);
                })),
            );
        }

        let dot_toggle = toggle(
            "xh-dot-toggle",
            "Center dot",
            Some(
                if cfg.shape == CrosshairShape::Dot || cfg.shape == CrosshairShape::CircleDot {
                    "This shape always shows the center dot.".into()
                } else {
                    "Add a dot in the center of the crosshair.".into()
                },
            ),
            cfg.dot || cfg.shape == CrosshairShape::Dot || cfg.shape == CrosshairShape::CircleDot,
        )
        .flex_1().min_w(px(0.0))
        .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let shape = this.effective_crosshair().shape;
            if shape == CrosshairShape::Dot || shape == CrosshairShape::CircleDot {
                return;
            }
            let dot = !this.effective_crosshair().dot;
            this.edit_custom(cx, |cfg| cfg.dot = dot);
        }));
        let dot_slider = self.slider(cx, SliderId::DotSize, "Dot size");
        let dot_row = div().flex().flex_row().items_center().gap(px(14.0)).child(dot_toggle).child(boxed().flex_1().min_w(px(200.0)).child(dot_slider));

        let arm_top = self.slider(cx, SliderId::ArmTop, "Top arm");
        let arm_bottom = self.slider(cx, SliderId::ArmBottom, "Bottom arm");
        let arm_left = self.slider(cx, SliderId::ArmLeft, "Left arm");
        let arm_right = self.slider(cx, SliderId::ArmRight, "Right arm");
        let thickness_slider = self.slider(cx, SliderId::Thickness, "Thickness");
        let gap_slider = self.slider(cx, SliderId::Gap, "Gap from center");
        let outline_toggle = toggle(
            "xh-outline-toggle",
            "Outline",
            Some("Draws a thin edge in the opposite tone (black behind light colours, white behind dark colours).".into()),
            cfg.outline,
        )
        .flex_1().min_w(px(0.0))
        .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let on = !this.effective_crosshair().outline;
            this.edit_custom(cx, |cfg| cfg.outline = on);
        }));
        let outline_slider = self.slider(cx, SliderId::OutlineThickness, "Outline thickness");
        let outline_opacity_slider = self.slider(cx, SliderId::OutlineOpacity, "Outline opacity");
        let outline_row = div().flex().flex_row().items_center().gap(px(14.0)).child(outline_toggle).child(boxed().flex_1().min_w(px(200.0)).child(outline_slider));

        let mut color_row = div().flex().flex_row().flex_wrap().items_center().gap(px(7.0));
        for (id, c_label, hex) in CROSSHAIR_COLORS {
            let active = cfg.color.eq_ignore_ascii_case(hex);
            let hex_owned = hex.to_string();
            color_row = color_row.child(
                div()
                    .id(format!("xh-color-{id}"))
                    .size(px(26.0))
                    .rounded(px(999.0))
                    .bg(crosshair_color(hex, 1.0))
                    .border_2()
                    .border_color(if active { c(ACCENT) } else { c(0x3a3b42) })
                    .cursor_pointer()
                    .hover(|s| s.border_color(c(ACCENT)))
                    .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let hex_owned = hex_owned.clone();
                        this.edit_custom(cx, move |cfg| cfg.color = hex_owned);
                        let _ = c_label;
                    })),
            );
        }
        let hex_field = self.field(cx, Field::Hex, FieldStyle::Hex, "#FFFFFF");
        color_row = color_row.child(hex_field);

        let opacity_slider = self.slider(cx, SliderId::Opacity, "Opacity");
        let dot_opacity_slider = self.slider(cx, SliderId::DotOpacity, "Center dot opacity");
        let rotation_slider = self.slider(cx, SliderId::Rotation, "Rotation");
        let scale_slider = self.slider(cx, SliderId::Scale, "Scale");

        // Share code (PC and phone): a short NAW1-… text, no server.
        let share_field = self.field(cx, Field::ShareCode, FieldStyle::Input, "Paste a NAW1-… code here");
        let share_copy = btn_small("xh-share-copy", "Copy code", false).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let code = noraway_core::share::encode_crosshair(&this.effective_crosshair());
            this.share_draft = code.clone();
            cx.write_to_clipboard(ClipboardItem::new_string(code));
            this.editing = None;
            this.toast(cx, "Crosshair share code copied. Paste it on the phone or on another PC.");
            cx.notify();
        }));
        let share_apply = btn_small("xh-share-apply", "Apply code", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let typed = this.share_draft.trim().to_string();
            let text = if typed.is_empty() {
                cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default()
            } else {
                typed
            };
            match noraway_core::share::decode_crosshair(&text) {
                Ok(cfg) => {
                    this.share_draft = text.trim().to_string();
                    this.editing = None;
                    this.edit(cx, move |s| {
                        s.crosshair.custom = cfg;
                        s.crosshair.selected_id = noraway_core::crosshair::CUSTOM_CROSSHAIR_ID.to_string();
                    });
                    this.toast(cx, "Crosshair applied from the share code.");
                }
                Err(msg) => this.toast(cx, msg),
            }
        }));
        let share_block = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(share_field)
            .child(div().flex().items_center().gap(px(8.0)).child(share_copy).child(share_apply))
            .child(div().text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child("Copy code makes a short NAW1-… text from your crosshair. Paste it into the phone app or another PC and press Apply code. With the box empty, Apply code reads the clipboard. Theme codes start with NAWT1- and go on the Theme tab. No server is used."));

        let _ = CROSSHAIR_SIZES;
        let custom_card = card().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(h2("Custom crosshair"))
                .child(badge(if custom { "Custom values" } else { "From preset" }, if custom { GOOD } else { MUTED })),
        ).child(copy_row).child(section("Shape", Some(shape_now.to_string()))).child(shape_grid).child(divider()).child(section("Colour", Some(cfg.color.to_uppercase()))).child(color_row).child(
            div().mt(px(10.0)).child(boxed().w_full().child(opacity_slider)),
        ).child(divider()).child(section("Center dot", None)).child(dot_row).when(has_separate_dot, |d| {
            d.child(div().mt(px(10.0)).child(boxed().w_full().child(dot_opacity_slider)))
        }).child(divider()).child(section("Arm lengths", Some("pixels from the center".into()))).child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(div().flex().flex_row().gap(px(10.0)).child(boxed().flex_1().child(arm_top)).child(boxed().flex_1().child(arm_bottom)))
                .child(div().flex().flex_row().gap(px(10.0)).child(boxed().flex_1().child(arm_left)).child(boxed().flex_1().child(arm_right)))
                .child(div().flex().flex_row().gap(px(10.0)).child(boxed().flex_1().child(thickness_slider)).child(boxed().flex_1().child(gap_slider))),
        ).child(divider()).child(section("Outline", None)).child(outline_row).when(cfg.outline, |d| {
            d.child(div().mt(px(10.0)).child(boxed().w_full().child(outline_opacity_slider)))
        }).child(divider()).child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(div().flex().flex_row().gap(px(10.0)).child(boxed().flex_1().child(rotation_slider)).child(boxed().flex_1().child(scale_slider)))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(DIM))
                        .line_height(px(17.0))
                        .child("Gap moves the arms away from the center. Scale multiplies the whole crosshair. Rotation turns it in degrees. Opacity fades the whole crosshair; Outline opacity and Center dot opacity fade those parts on their own (0% hides a part, 100% is solid)."),
                ),
        ).child(divider()).child(section("Share code", Some("PC and phone".into()))).child(share_block);

        // ===== overlay card =====
        let bullet = |strong: &'static str, text: &'static str| {
            div()
                .flex()
                .flex_row()
                .gap(px(7.0))
                .items_start()
                .child(div().mt(px(7.0)).child(dot(MUTED, 4.0)))
                .child(
                    div()
                        .flex_1().min_w(px(0.0))
                        .child(div().text_size(px(11.5)).text_color(c(MUTED)).line_height(px(17.0)).child(format!("{strong} {text}"))),
                )
        };
        let overlay_note_1 = if overlay_ok {
            "Real overlay window: Noraway opens a separate transparent window without a frame. It is always on top, never takes focus, ignores the mouse and keyboard (clicks and keys go through to the game) and has no taskbar button. It sits in the center of the chosen screen (the primary screen by default). Exclusive fullscreen games can still cover it; use windowed or borderless fullscreen."
        } else {
            "No live overlay window in the Linux build: the crosshair screen shows the live preview only. The real overlay over other apps is in the Windows build and in the Android app (with the overlay permission)."
        };
        let overlay_note_2 = if overlay_ok {
            "This window is a small raw Win32 layered window on its own thread, not a GPUI window. GPUI has no click-through transparent window on Windows, so only the overlay uses raw Win32 calls; the mask is made by a pure Rust anti-aliased rasteriser."
        } else {
            "On Windows the overlay is a small raw Win32 layered window. On Android it is a system overlay view. On Linux the GPUI window draws the preview; the same presets and custom values are used on every platform."
        };
        let overlay_card = card().mt(px(16.0)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(h2("How the overlay works"))
                .child(badge(
                    if overlay_ok { "Windows overlay" } else { "Linux: preview only" },
                    if overlay_ok { GOOD } else { WARN },
                )),
        ).child(
            div().mt(px(10.0)).child(note_box(overlay_note_1, MUTED)),
        ).child(
            div().mt(px(8.0)).child(note_box(overlay_note_2, MUTED)),
        ).child(
            div()
                .mt(px(8.0))
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(c(INSET))
                .border_1()
                .border_color(c(BORDER_SOFT))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(label("What is and is not protected"))
                .child(bullet("Fully external:", "Noraway only draws a transparent window above the screen. It does not inject into the game, does not read game memory, does not hook the game, and puts no files in the game folder or renamed game files."))
                .child(bullet("Screen capture (Windows 10 version 2004 and newer):", "Noraway asks Windows to keep the overlay out of screen captures with SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE). Screen shares, recordings and clips should not show the crosshair. On older Windows versions the overlay falls back to a black box in captures when Windows allows it."))
                .child(bullet("Never in front as an active window:", "the overlay cannot take focus, has no taskbar button, and takes no mouse or keyboard input."))
                .child(bullet("Not protected:", "Noraway cannot hide the app from anti-cheat tools and does not promise that the overlay is undetectable. A crosshair overlay can still break the rules of competitive games and lead to a ban. Exclusive fullscreen games can cover it.")),
        ).child(
            div().mt(px(8.0)).child(note_box(
                "Saved: the selected preset, your custom values, the preview choice and the on/off state are saved with the rest of your Noraway settings and come back after a restart.",
                MUTED,
            )),
        ).child(
            div()
                .mt(px(8.0))
                .text_size(px(11.0))
                .text_color(c(DIM))
                .child("Crosshair presets, custom editor and overlay are original work of this Rust edition (MIT licence, made for nyancat135). See the README credits."),
        );

        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .child(div().flex().flex_col().flex_1().min_w(px(0.0)).child(preview_card).child(gallery_card).child(presets_card))
            .child(div().flex().flex_col().w(relative(0.40)).min_w(px(500.0)).max_w(px(760.0)).flex_shrink_0().child(custom_card).child(overlay_card))
            .into_any_element()
    }
}

fn shape_id_local(shape: CrosshairShape) -> &'static str {
    noraway_core::crosshair::shape_id(shape)
}

trait ShapeLabel {
    fn shape_label(&self) -> String;
}

impl ShapeLabel for CrosshairConfig {
    fn shape_label(&self) -> String {
        shape_label(self.shape).to_string()
    }
}
