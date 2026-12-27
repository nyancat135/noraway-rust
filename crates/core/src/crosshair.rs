//! Crosshair presets, custom crosshair config, validation and the primitives
//! that both the on-screen preview and the Windows overlay draw.

use serde_json::Value;

use crate::types::{CrosshairConfig, CrosshairPreviewMode, CrosshairPreset, CrosshairShape, CrosshairState};

pub const CROSSHAIR_SHAPES: [(CrosshairShape, &str); 10] = [
    (CrosshairShape::Dot, "Dot"),
    (CrosshairShape::Plus, "Plus"),
    (CrosshairShape::Cross, "Cross"),
    (CrosshairShape::T, "T-shape"),
    (CrosshairShape::Circle, "Circle"),
    (CrosshairShape::CircleDot, "Circle + dot"),
    (CrosshairShape::Chevron, "Chevron"),
    (CrosshairShape::Brackets, "Brackets"),
    (CrosshairShape::Triangle, "Triangle"),
    (CrosshairShape::X, "X"),
];

pub const CROSSHAIR_COLORS: [(&str, &str, &str); 7] = [
    ("white", "White", "#ffffff"),
    ("black", "Black", "#000000"),
    ("green", "Green", "#39ff88"),
    ("red", "Red", "#ff3b4e"),
    ("cyan", "Cyan", "#22e6ff"),
    ("yellow", "Yellow", "#ffe14a"),
    ("pink", "Pink", "#ff5fc8"),
];

pub const CROSSHAIR_SIZES: [(&str, &str, f32); 3] = [
    ("small", "Small", 0.75),
    ("medium", "Medium", 1.0),
    ("large", "Large", 1.4),
];

fn size_by_color(id: &str) -> &'static str {
    match id {
        "white" => "medium",
        "black" => "small",
        "green" => "large",
        "red" => "small",
        "cyan" => "medium",
        "yellow" => "small",
        "pink" => "large",
        _ => "medium",
    }
}

pub const DOT_SIZE_LIMITS: (f32, f32) = (1.0, 20.0);
pub const ARM_LIMITS: (f32, f32) = (0.0, 60.0);
pub const THICKNESS_LIMITS: (f32, f32) = (1.0, 12.0);
pub const GAP_LIMITS: (f32, f32) = (0.0, 40.0);
pub const OUTLINE_THICKNESS_LIMITS: (f32, f32) = (0.5, 6.0);
pub const OPACITY_LIMITS: (f32, f32) = (0.0, 1.0);
pub const ROTATION_LIMITS: (f32, f32) = (0.0, 360.0);
pub const SCALE_LIMITS: (f32, f32) = (0.5, 3.0);

pub const CUSTOM_CROSSHAIR_ID: &str = "custom";

pub fn default_custom_crosshair() -> CrosshairConfig {
    CrosshairConfig {
        shape: CrosshairShape::Plus,
        dot: false,
        dot_size: 4.0,
        arm_top: 10.0,
        arm_bottom: 10.0,
        arm_left: 10.0,
        arm_right: 10.0,
        thickness: 2.0,
        gap: 4.0,
        outline: true,
        outline_thickness: 1.0,
        color: "#39ff88".to_string(),
        opacity: 1.0,
        outline_opacity: 1.0,
        dot_opacity: 1.0,
        rotation: 0.0,
        scale: 1.0,
    }
}

pub fn shape_label(shape: CrosshairShape) -> &'static str {
    CROSSHAIR_SHAPES
        .iter()
        .find(|(s, _)| *s == shape)
        .map(|(_, l)| *l)
        .unwrap_or("Custom")
}

pub fn shape_base(shape: CrosshairShape) -> CrosshairConfig {
    let base = default_custom_crosshair();
    let with = |f: &dyn Fn(&mut CrosshairConfig)| {
        let mut c = base.clone();
        c.shape = shape;
        f(&mut c);
        c
    };
    match shape {
        CrosshairShape::Dot => with(&|c| {
            c.dot = true;
            c.dot_size = 5.0;
            c.arm_top = 0.0;
            c.arm_bottom = 0.0;
            c.arm_left = 0.0;
            c.arm_right = 0.0;
            c.gap = 0.0;
        }),
        CrosshairShape::Plus => with(&|c| {
            c.arm_top = 10.0;
            c.arm_bottom = 10.0;
            c.arm_left = 10.0;
            c.arm_right = 10.0;
            c.gap = 4.0;
        }),
        CrosshairShape::Cross => with(&|c| {
            c.arm_top = 18.0;
            c.arm_bottom = 18.0;
            c.arm_left = 18.0;
            c.arm_right = 18.0;
            c.gap = 0.0;
        }),
        CrosshairShape::T => with(&|c| {
            c.arm_top = 12.0;
            c.arm_bottom = 0.0;
            c.arm_left = 12.0;
            c.arm_right = 12.0;
            c.gap = 2.0;
        }),
        CrosshairShape::Circle => with(&|c| {
            c.arm_top = 14.0;
            c.arm_bottom = 14.0;
            c.arm_left = 14.0;
            c.arm_right = 14.0;
            c.gap = 0.0;
        }),
        CrosshairShape::CircleDot => with(&|c| {
            c.dot = true;
            c.dot_size = 3.0;
            c.arm_top = 15.0;
            c.arm_bottom = 15.0;
            c.arm_left = 15.0;
            c.arm_right = 15.0;
            c.gap = 0.0;
        }),
        CrosshairShape::Chevron => with(&|c| {
            c.arm_top = 10.0;
            c.arm_bottom = 10.0;
            c.arm_left = 10.0;
            c.arm_right = 10.0;
            c.gap = 4.0;
        }),
        CrosshairShape::Brackets => with(&|c| {
            c.arm_top = 8.0;
            c.arm_bottom = 8.0;
            c.arm_left = 8.0;
            c.arm_right = 8.0;
            c.gap = 2.0;
        }),
        CrosshairShape::Triangle => with(&|c| {
            c.arm_top = 10.0;
            c.arm_bottom = 10.0;
            c.arm_left = 11.0;
            c.arm_right = 11.0;
            c.gap = 6.0;
        }),
        CrosshairShape::X => with(&|c| {
            c.arm_top = 10.0;
            c.arm_bottom = 10.0;
            c.arm_left = 10.0;
            c.arm_right = 10.0;
            c.gap = 3.0;
        }),
    }
}

/// 70 ready-made crosshairs: 10 shapes x 7 colours, sized by colour.
pub fn build_presets() -> Vec<CrosshairPreset> {
    let mut list = Vec::with_capacity(70);
    for (shape, shape_name) in CROSSHAIR_SHAPES {
        for (color_id, color_name, hex) in CROSSHAIR_COLORS {
            let size_id = size_by_color(color_id);
            let (_, size_name, factor) = CROSSHAIR_SIZES
                .iter()
                .find(|(id, _, _)| *id == size_id)
                .copied()
                .unwrap_or(("medium", "Medium", 1.0));
            let mut config = shape_base(shape);
            config.color = hex.to_string();
            config.outline = true;
            config.outline_thickness = 1.0;
            config.opacity = 1.0;
            config.outline_opacity = 1.0;
            config.dot_opacity = 1.0;
            config.rotation = 0.0;
            config.scale = factor;
            list.push(CrosshairPreset {
                id: format!("ch-{}-{}", shape_id(shape), color_id),
                name: format!("{shape_name} {color_name} · {size_name}"),
                config,
            });
        }
    }
    list
}

pub fn shape_id(shape: CrosshairShape) -> &'static str {
    match shape {
        CrosshairShape::Dot => "dot",
        CrosshairShape::Plus => "plus",
        CrosshairShape::Cross => "cross",
        CrosshairShape::T => "t",
        CrosshairShape::Circle => "circle",
        CrosshairShape::CircleDot => "circle-dot",
        CrosshairShape::Chevron => "chevron",
        CrosshairShape::Brackets => "brackets",
        CrosshairShape::Triangle => "triangle",
        CrosshairShape::X => "x",
    }
}

pub fn crosshair_preset(id: &str) -> Option<CrosshairPreset> {
    build_presets().into_iter().find(|p| p.id == id)
}

pub fn active_crosshair_config(c: &CrosshairState) -> CrosshairConfig {
    if c.selected_id == CUSTOM_CROSSHAIR_ID {
        return c.custom.clone();
    }
    crosshair_preset(&c.selected_id)
        .map(|p| p.config)
        .unwrap_or_else(|| c.custom.clone())
}

pub fn create_default_crosshair() -> CrosshairState {
    let dot = crosshair_preset("ch-dot-white")
        .map(|p| p.config)
        .unwrap_or_else(default_custom_crosshair);
    let _ = dot;
    CrosshairState {
        enabled: false,
        selected_id: "ch-dot-white".to_string(),
        custom: default_custom_crosshair(),
        preview: CrosshairPreviewMode::Game,
        overlay_monitor: 0,
        overlay_hotkey: "F8".to_string(),
    }
}

// ---------- validation / migration ----------

pub fn is_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn clamp_f(v: f64, min: f32, max: f32, fallback: f32) -> f32 {
    if !v.is_finite() {
        return fallback;
    }
    (v as f32).clamp(min, max)
}

fn clamp_step(v: Option<f64>, min: f32, max: f32, fallback: f32, step: f32) -> f32 {
    let c = clamp_f(v.unwrap_or(fallback as f64), min, max, fallback);
    (c / step).round() * step
}

pub fn clamp_crosshair_config(raw: Option<&Value>, fallback: &CrosshairConfig) -> CrosshairConfig {
    let Some(r) = raw.and_then(Value::as_object) else {
        return fallback.clone();
    };
    let shape = r
        .get("shape")
        .and_then(|v| serde_json::from_value::<CrosshairShape>(v.clone()).ok())
        .unwrap_or(fallback.shape);
    let num = |key: &str| r.get(key).and_then(Value::as_f64);
    let boolean = |key: &str| r.get(key).and_then(Value::as_bool);
    let color = r
        .get("color")
        .and_then(Value::as_str)
        .filter(|c| is_hex_color(c))
        .map(|c| c.to_lowercase())
        .unwrap_or_else(|| fallback.color.clone());
    CrosshairConfig {
        shape,
        dot: boolean("dot").unwrap_or(fallback.dot),
        dot_size: clamp_step(num("dotSize"), DOT_SIZE_LIMITS.0, DOT_SIZE_LIMITS.1, fallback.dot_size, 0.5),
        arm_top: clamp_step(num("armTop"), ARM_LIMITS.0, ARM_LIMITS.1, fallback.arm_top, 1.0),
        arm_bottom: clamp_step(num("armBottom"), ARM_LIMITS.0, ARM_LIMITS.1, fallback.arm_bottom, 1.0),
        arm_left: clamp_step(num("armLeft"), ARM_LIMITS.0, ARM_LIMITS.1, fallback.arm_left, 1.0),
        arm_right: clamp_step(num("armRight"), ARM_LIMITS.0, ARM_LIMITS.1, fallback.arm_right, 1.0),
        thickness: clamp_step(num("thickness"), THICKNESS_LIMITS.0, THICKNESS_LIMITS.1, fallback.thickness, 0.5),
        gap: clamp_step(num("gap"), GAP_LIMITS.0, GAP_LIMITS.1, fallback.gap, 1.0),
        outline: boolean("outline").unwrap_or(fallback.outline),
        outline_thickness: clamp_step(
            num("outlineThickness"),
            OUTLINE_THICKNESS_LIMITS.0,
            OUTLINE_THICKNESS_LIMITS.1,
            fallback.outline_thickness,
            0.5,
        ),
        color,
        opacity: clamp_step(num("opacity"), OPACITY_LIMITS.0, OPACITY_LIMITS.1, fallback.opacity, 0.01),
        outline_opacity: clamp_step(num("outlineOpacity"), OPACITY_LIMITS.0, OPACITY_LIMITS.1, fallback.outline_opacity, 0.01),
        dot_opacity: clamp_step(num("dotOpacity"), OPACITY_LIMITS.0, OPACITY_LIMITS.1, fallback.dot_opacity, 0.01),
        rotation: clamp_step(num("rotation"), ROTATION_LIMITS.0, ROTATION_LIMITS.1, fallback.rotation, 1.0),
        scale: clamp_step(num("scale"), SCALE_LIMITS.0, SCALE_LIMITS.1, fallback.scale, 0.05),
    }
}

pub fn migrate_crosshair(raw: Option<&Value>) -> CrosshairState {
    let base = create_default_crosshair();
    let Some(r) = raw.and_then(Value::as_object) else {
        return base;
    };
    let selected = r.get("selectedId").and_then(Value::as_str).unwrap_or("");
    let selected_id = if selected == CUSTOM_CROSSHAIR_ID || crosshair_preset(selected).is_some() {
        selected.to_string()
    } else {
        base.selected_id.clone()
    };
    CrosshairState {
        enabled: r.get("enabled").and_then(Value::as_bool).unwrap_or(base.enabled),
        selected_id,
        custom: clamp_crosshair_config(r.get("custom"), &base.custom),
        preview: r
            .get("preview")
            .and_then(|v| serde_json::from_value::<CrosshairPreviewMode>(v.clone()).ok())
            .unwrap_or(base.preview),
        overlay_monitor: r
            .get("overlayMonitor")
            .and_then(Value::as_u64)
            .map(|v| v.min(16) as u32)
            .unwrap_or(base.overlay_monitor),
        overlay_hotkey: match r.get("overlayHotkey").and_then(Value::as_str) {
            Some(v) if v.is_empty() => String::new(),
            Some(v) if crate::keymap::overlay_key_valid(v) => v.to_string(),
            Some(_) => base.overlay_hotkey.clone(),
            None => base.overlay_hotkey.clone(),
        },
    }
}

// ---------- primitives ----------

pub type Point = (f32, f32);

#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Line { x1: f32, y1: f32, x2: f32, y2: f32 },
    Ring { r: f32 },
    Dot { r: f32 },
    Polyline(Vec<Point>),
    Polygon(Vec<Point>),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct BuiltPrims {
    pub strokes: Vec<Prim>,
    pub dots: Vec<Prim>,
    /// extra rotation added by the shape (X turns the arms 45 degrees)
    pub extra_rotation: f32,
}

pub fn hex_to_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 {
        return (255, 255, 255);
    }
    match u32::from_str_radix(h, 16) {
        Ok(n) => (((n >> 16) & 255) as u8, ((n >> 8) & 255) as u8, (n & 255) as u8),
        Err(_) => (255, 255, 255),
    }
}

/// Pick an outline that shows up on both dark and bright backgrounds.
pub fn outline_color_for(color: &str) -> &'static str {
    let (r, g, b) = hex_to_rgb(color);
    let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
    if lum > 0.55 { "#000000" } else { "#ffffff" }
}

pub fn build_prims(cfg: &CrosshairConfig) -> BuiltPrims {
    let mut out = BuiltPrims::default();
    let a = |v: f32| v.max(0.0);
    let (gap, arm_top, arm_bottom, arm_left, arm_right) =
        (cfg.gap, cfg.arm_top, cfg.arm_bottom, cfg.arm_left, cfg.arm_right);
    let r = ((a(arm_left) + a(arm_right)) / 2.0).max(2.0);

    let add_arms = |out: &mut BuiltPrims, top: bool, bottom: bool| {
        if top && arm_top > 0.0 {
            out.strokes.push(Prim::Line { x1: 0.0, y1: -gap, x2: 0.0, y2: -(gap + arm_top) });
        }
        if bottom && arm_bottom > 0.0 {
            out.strokes.push(Prim::Line { x1: 0.0, y1: gap, x2: 0.0, y2: gap + arm_bottom });
        }
        if arm_left > 0.0 {
            out.strokes.push(Prim::Line { x1: -gap, y1: 0.0, x2: -(gap + arm_left), y2: 0.0 });
        }
        if arm_right > 0.0 {
            out.strokes.push(Prim::Line { x1: gap, y1: 0.0, x2: gap + arm_right, y2: 0.0 });
        }
    };

    match cfg.shape {
        CrosshairShape::Dot => out.dots.push(Prim::Dot { r: (cfg.dot_size / 2.0).max(0.5) }),
        CrosshairShape::Plus | CrosshairShape::Cross => add_arms(&mut out, true, true),
        CrosshairShape::T => add_arms(&mut out, true, false),
        CrosshairShape::X => {
            add_arms(&mut out, true, true);
            out.extra_rotation = 45.0;
        }
        CrosshairShape::Circle => out.strokes.push(Prim::Ring { r }),
        CrosshairShape::CircleDot => {
            out.strokes.push(Prim::Ring { r });
            out.dots.push(Prim::Dot { r: (cfg.dot_size / 2.0).max(0.5) });
        }
        CrosshairShape::Chevron => out.strokes.push(Prim::Polyline(vec![
            (-(gap + arm_left), gap + arm_bottom),
            (0.0, -(gap + arm_top)),
            (gap + arm_right, gap + arm_bottom),
        ])),
        CrosshairShape::Brackets => {
            let s = r + gap;
            out.strokes.push(Prim::Polyline(vec![(-s, -s + arm_top), (-s, -s), (-s + arm_left, -s)]));
            out.strokes.push(Prim::Polyline(vec![(s - arm_right, -s), (s, -s), (s, -s + arm_top)]));
            out.strokes.push(Prim::Polyline(vec![(-s, s - arm_bottom), (-s, s), (-s + arm_left, s)]));
            out.strokes.push(Prim::Polyline(vec![(s - arm_right, s), (s, s), (s, s - arm_bottom)]));
        }
        CrosshairShape::Triangle => out.strokes.push(Prim::Polygon(vec![
            (0.0, -(gap + arm_top)),
            (-(gap + arm_left), gap + arm_bottom),
            (gap + arm_right, gap + arm_bottom),
        ])),
    }

    // Center dot on every shape when the user turns it on (dot shapes already have one).
    if cfg.dot && cfg.shape != CrosshairShape::Dot && cfg.shape != CrosshairShape::CircleDot {
        out.dots.push(Prim::Dot { r: (cfg.dot_size / 2.0).max(0.5) });
    }
    out
}

/// Short text for the custom editor and tests.
pub fn crosshair_summary(cfg: &CrosshairConfig) -> String {
    format!(
        "{} · {} · {}% · ×{:.2}",
        shape_label(cfg.shape),
        cfg.color.to_uppercase(),
        (cfg.opacity * 100.0).round() as i32,
        cfg.scale
    )
}

/// The SVG markup of a crosshair. Used for nothing at runtime (the overlay is
/// drawn by `crosshair_raster`); handy for debugging and tests.
pub fn crosshair_svg(cfg: &CrosshairConfig, size: u32) -> String {
    let built = build_prims(cfg);
    let color = if is_hex_color(&cfg.color) { cfg.color.as_str() } else { "#ffffff" };
    let sw = cfg.thickness.max(0.5);
    let occl = outline_color_for(color);
    let ot = if cfg.outline { cfg.outline_thickness.max(0.0) } else { 0.0 };
    let mut outline = String::new();
    let mut main = String::new();
    let mut dots = String::new();
    for p in &built.strokes {
        if ot > 0.0 {
            outline.push_str(&svg_prim(p, occl, sw + ot * 2.0));
        }
        main.push_str(&svg_prim(p, color, sw));
    }
    for p in &built.dots {
        if let Prim::Dot { r } = p {
            if ot > 0.0 {
                outline.push_str(&format!("<circle cx=\"0\" cy=\"0\" r=\"{}\" fill=\"{occl}\"/>", r + ot));
            }
            dots.push_str(&format!("<circle cx=\"0\" cy=\"0\" r=\"{r}\" fill=\"{color}\"/>"));
        }
    }
    let rotation = (cfg.rotation + built.extra_rotation) % 360.0;
    let scale = cfg.scale.max(0.1);
    let opacity = cfg.opacity.clamp(0.0, 1.0);
    let outline_opacity = cfg.outline_opacity.clamp(0.0, 1.0);
    let dot_opacity = cfg.dot_opacity.clamp(0.0, 1.0);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-200 -200 400 400\" width=\"{size}\" height=\"{size}\" opacity=\"{opacity:.2}\"><g transform=\"rotate({rotation}) scale({scale})\"><g opacity=\"{outline_opacity:.2}\">{outline}</g>{main}<g opacity=\"{dot_opacity:.2}\">{dots}</g></g></svg>"
    )
}

fn svg_prim(p: &Prim, stroke: &str, w: f32) -> String {
    let w = w.max(0.2);
    match p {
        Prim::Line { x1, y1, x2, y2 } => format!(
            "<line x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{w}\"/>"
        ),
        Prim::Ring { r } => format!(
            "<circle cx=\"0\" cy=\"0\" r=\"{r}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{w}\"/>"
        ),
        Prim::Polyline(pts) => {
            let pts: Vec<String> = pts.iter().map(|(x, y)| format!("{x},{y}")).collect();
            format!(
                "<polyline points=\"{}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{w}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                pts.join(" ")
            )
        }
        Prim::Polygon(pts) => {
            let pts: Vec<String> = pts.iter().map(|(x, y)| format!("{x},{y}")).collect();
            format!(
                "<polygon points=\"{}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{w}\" stroke-linejoin=\"round\"/>",
                pts.join(" ")
            )
        }
        Prim::Dot { .. } => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_seventy_presets_with_unique_ids() {
        let presets = build_presets();
        assert_eq!(presets.len(), 70);
        let mut ids: Vec<&str> = presets.iter().map(|p| p.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 70);
        assert!(crosshair_preset("ch-dot-white").is_some());
        assert!(crosshair_preset("ch-x-pink").is_some());
        assert!(crosshair_preset("nope").is_none());
        let p = crosshair_preset("ch-dot-white").unwrap();
        assert_eq!(p.name, "Dot White · Medium");
        assert_eq!(p.config.scale, 1.0);
        assert_eq!(crosshair_preset("ch-plus-green").unwrap().config.scale, 1.4);
    }

    #[test]
    fn active_config_follows_selection() {
        let mut c = create_default_crosshair();
        assert_eq!(active_crosshair_config(&c).color, "#ffffff");
        c.selected_id = CUSTOM_CROSSHAIR_ID.to_string();
        assert_eq!(active_crosshair_config(&c).color, "#39ff88");
        c.selected_id = "missing".to_string();
        assert_eq!(active_crosshair_config(&c).color, "#39ff88");
    }

    #[test]
    fn config_is_clamped() {
        let raw = serde_json::json!({
            "shape": "triangle", "dotSize": 999, "armTop": -5, "thickness": 0, "opacity": 5,
            "color": "#ABCDEF", "rotation": 400, "scale": 99, "outlineThickness": 0.1, "dot": true
        });
        let c = clamp_crosshair_config(Some(&raw), &default_custom_crosshair());
        assert_eq!(c.shape, CrosshairShape::Triangle);
        assert_eq!(c.dot_size, 20.0);
        assert_eq!(c.arm_top, 0.0);
        assert_eq!(c.thickness, 1.0);
        assert_eq!(c.opacity, 1.0);
        assert_eq!(c.color, "#abcdef");
        assert_eq!(c.rotation, 360.0);
        assert_eq!(c.scale, 3.0);
        assert_eq!(c.outline_thickness, 0.5);
        assert!(c.dot);
        // missing fields keep the fallback
        let c2 = clamp_crosshair_config(Some(&serde_json::json!({"bad color": 1, "color": "zzz"})), &default_custom_crosshair());
        assert_eq!(c2.color, "#39ff88");
        assert_eq!(c2.gap, 4.0);
        assert_eq!(c2.opacity, 1.0);
        assert_eq!(c2.outline_opacity, 1.0);
        assert_eq!(c2.dot_opacity, 1.0);
    }

    #[test]
    fn transparency_ranges_from_zero_to_full() {
        let d = default_custom_crosshair();
        assert_eq!(d.opacity, 1.0);
        assert_eq!(d.outline_opacity, 1.0);
        assert_eq!(d.dot_opacity, 1.0);
        let zero = serde_json::json!({"opacity": 0, "outlineOpacity": 0, "dotOpacity": 0});
        let c = clamp_crosshair_config(Some(&zero), &d);
        assert_eq!(c.opacity, 0.0);
        assert_eq!(c.outline_opacity, 0.0);
        assert_eq!(c.dot_opacity, 0.0);
        let high = serde_json::json!({"opacity": 3, "outlineOpacity": -2, "dotOpacity": 9});
        let c = clamp_crosshair_config(Some(&high), &d);
        assert_eq!(c.opacity, 1.0);
        assert_eq!(c.outline_opacity, 0.0);
        assert_eq!(c.dot_opacity, 1.0);
        // Old saved files without the part fields get full opacity for them.
        let old = serde_json::json!({"opacity": 0.4});
        let c = clamp_crosshair_config(Some(&old), &d);
        assert!((c.opacity - 0.4).abs() < 0.001, "opacity was {}", c.opacity);
        assert_eq!(c.outline_opacity, 1.0);
        assert_eq!(c.dot_opacity, 1.0);
    }

    #[test]
    fn migrate_crosshair_keeps_good_values() {
        let c = migrate_crosshair(Some(&serde_json::json!({
            "enabled": true, "selectedId": "ch-plus-green", "preview": "bright"
        })));
        assert!(c.enabled);
        assert_eq!(c.selected_id, "ch-plus-green");
        assert_eq!(c.preview, CrosshairPreviewMode::Bright);
        let bad = migrate_crosshair(Some(&serde_json::json!({"selectedId": "nope", "preview": "neon"})));
        assert_eq!(bad.selected_id, "ch-dot-white");
        assert_eq!(bad.preview, CrosshairPreviewMode::Game);
        assert_eq!(migrate_crosshair(None), create_default_crosshair());
    }

    #[test]
    fn outline_flips_with_brightness() {
        assert_eq!(outline_color_for("#ffffff"), "#000000");
        assert_eq!(outline_color_for("#000000"), "#ffffff");
        assert_eq!(outline_color_for("#39ff88"), "#000000");
        assert_eq!(outline_color_for("#ff3b4e"), "#ffffff");
    }

    #[test]
    fn primitives_for_every_shape() {
        for (shape, _) in CROSSHAIR_SHAPES {
            let mut cfg = shape_base(shape);
            cfg.color = "#ffffff".to_string();
            let built = build_prims(&cfg);
            assert!(!built.strokes.is_empty() || !built.dots.is_empty(), "{shape:?} has no primitives");
            let svg = crosshair_svg(&cfg, 46);
            assert!(svg.contains("<svg"));
            let _ = crosshair_summary(&cfg);
        }
        let mut x = shape_base(CrosshairShape::X);
        assert_eq!(build_prims(&x).extra_rotation, 45.0);
        x.shape = CrosshairShape::Plus;
        x.dot = true;
        assert_eq!(build_prims(&x).dots.len(), 1);
    }
}
