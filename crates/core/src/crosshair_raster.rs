//! Software renderer for the crosshair overlay.
//!
//! The Windows overlay is a layered window that takes a 32-bit premultiplied
//! BGRA bitmap (top-down). This module turns a `CrosshairConfig` into that
//! bitmap with anti-aliased lines and circles. It has no platform calls, so
//! the exact pixels the overlay shows can be tested on any system.
//!
//! Coordinates follow the SVG view box [-200, 200]: a crosshair value of 10
//! units is 10/400 of the overlay box size, multiplied by `scale`.

use crate::crosshair::{Prim, build_prims, hex_to_rgb, is_hex_color, outline_color_for};
use crate::types::CrosshairConfig;

/// A rendered overlay image: `size` x `size` pixels, BGRA, premultiplied alpha, top-down.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayRaster {
    pub size: u32,
    pub bgra: Vec<u8>,
}

impl OverlayRaster {
    pub fn pixel(&self, x: u32, y: u32) -> (u8, u8, u8, u8) {
        let i = ((y * self.size + x) * 4) as usize;
        (self.bgra[i], self.bgra[i + 1], self.bgra[i + 2], self.bgra[i + 3])
    }
}

/// Distance from point (px,py) to segment a-b (round caps).
fn dist_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
    };
    let (cx, cy) = (ax + dx * t, ay + dy * t);
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

/// Signed distance to a butt-capped line segment of half-width `half_w`.
fn sdf_butt_line(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32, half_w: f32) -> f32 {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len = (dx * dx + dy * dy).sqrt().max(1e-4);
    let (ux, uy) = (dx / len, dy / len);
    let (mx, my) = ((x1 + x2) * 0.5, (y1 + y2) * 0.5);
    // distance along the line from the midpoint, and across it
    let along = (px - mx) * ux + (py - my) * uy;
    let across = -(px - mx) * uy + (py - my) * ux;
    let qx = along.abs() - len * 0.5;
    let qy = across.abs() - half_w;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside
}

/// Signed distance to a stroke primitive. Negative = inside the stroke.
/// `half_w` is in the same (local) units as x and y.
fn sdf_stroke(prim: &Prim, x: f32, y: f32, half_w: f32) -> f32 {
    match prim {
        Prim::Line { x1, y1, x2, y2 } => sdf_butt_line(x, y, *x1, *y1, *x2, *y2, half_w),
        Prim::Ring { r } => ((x * x + y * y).sqrt() - r).abs() - half_w,
        Prim::Polyline(pts) => {
            let mut best = f32::MAX;
            for w in pts.windows(2) {
                let d = dist_to_segment(x, y, w[0].0, w[0].1, w[1].0, w[1].1);
                best = best.min(d);
            }
            best - half_w
        }
        Prim::Polygon(pts) => {
            let mut best = f32::MAX;
            let n = pts.len();
            for i in 0..n {
                let a = pts[i];
                let b = pts[(i + 1) % n];
                let d = dist_to_segment(x, y, a.0, a.1, b.0, b.1);
                best = best.min(d);
            }
            best - half_w
        }
        Prim::Dot { .. } => f32::MAX,
    }
}

fn dot_coverage(radius: f32, x: f32, y: f32, scale: f32) -> f32 {
    let d = (x * x + y * y).sqrt() - radius;
    (0.5 - d * scale).clamp(0.0, 1.0)
}

fn stroke_coverage(prim: &Prim, x: f32, y: f32, half_w: f32, scale: f32) -> f32 {
    let d = sdf_stroke(prim, x, y, half_w);
    (0.5 - d * scale).clamp(0.0, 1.0)
}

/// One straight-alpha layer over another: `dst` holds premultiplied-by-alpha
/// straight colour in `[0..3]` and coverage in `[3]`.
fn layer_over(dst: &mut [f32; 4], sr: f32, sg: f32, sb: f32, sa: f32) {
    if sa <= 0.0 {
        return;
    }
    let da = dst[3];
    let out_a = sa + da * (1.0 - sa);
    if out_a > 0.0 {
        dst[0] = (sr * sa + dst[0] * da * (1.0 - sa)) / out_a;
        dst[1] = (sg * sa + dst[1] * da * (1.0 - sa)) / out_a;
        dst[2] = (sb * sa + dst[2] * da * (1.0 - sa)) / out_a;
        dst[3] = out_a;
    }
}

/// Render one crosshair into a `box_px` x `box_px` premultiplied BGRA bitmap.
/// This is the exact image the overlay window shows (centered).
pub fn render_crosshair(cfg: &CrosshairConfig, box_px: u32) -> OverlayRaster {
    let n = box_px.max(8) as usize;
    let mut bgra = vec![0u8; n * n * 4];
    let built = build_prims(cfg);
    let color_hex = if is_hex_color(&cfg.color) {
        cfg.color.as_str()
    } else {
        "#ffffff"
    };
    let (cr, cg, cb) = hex_to_rgb(color_hex);
    let (or, og, ob) = hex_to_rgb(outline_color_for(color_hex));
    let sw = cfg.thickness.max(0.5);
    let ot = if cfg.outline {
        cfg.outline_thickness.max(0.0)
    } else {
        0.0
    };
    let scale = (n as f32 / 400.0) * cfg.scale.clamp(0.1, 10.0);
    let center = n as f32 / 2.0;
    let rot = (cfg.rotation + built.extra_rotation).to_radians();
    let (sin, cos) = rot.sin_cos();
    let opacity = cfg.opacity.clamp(0.0, 1.0);
    let outline_alpha = opacity * cfg.outline_opacity.clamp(0.0, 1.0);
    let dot_alpha = opacity * cfg.dot_opacity.clamp(0.0, 1.0);
    let half_sw = sw * 0.5;
    let half_ot = half_sw + ot;

    for py in 0..n {
        let dy = (py as f32 + 0.5 - center) / scale;
        for px in 0..n {
            let dx = (px as f32 + 0.5 - center) / scale;
            // rotate the pixel back into the crosshair's own axes
            let x = dx * cos + dy * sin;
            let y = -dx * sin + dy * cos;

            let mut cov_outline = 0.0f32;
            let mut cov_stroke = 0.0f32;
            let mut cov_dot = 0.0f32;
            for p in &built.strokes {
                cov_stroke = cov_stroke.max(stroke_coverage(p, x, y, half_sw, scale));
                if ot > 0.0 {
                    cov_outline = cov_outline.max(stroke_coverage(p, x, y, half_ot, scale));
                }
            }
            for p in &built.dots {
                if let Prim::Dot { r } = p {
                    cov_dot = cov_dot.max(dot_coverage(*r, x, y, scale));
                    if ot > 0.0 {
                        cov_outline = cov_outline.max(dot_coverage(*r + ot, x, y, scale));
                    }
                }
            }
            let a_o = cov_outline.clamp(0.0, 1.0) * outline_alpha;
            let a_s = cov_stroke.clamp(0.0, 1.0) * opacity;
            let a_d = cov_dot.clamp(0.0, 1.0) * dot_alpha;
            if a_o <= 0.0 && a_s <= 0.0 && a_d <= 0.0 {
                continue;
            }
            // Layers from back to front: outline, main lines, center dot. Each
            // part uses its own opacity, and the whole crosshair uses `opacity`.
            let mut out = [0.0f32; 4];
            layer_over(&mut out, or as f32, og as f32, ob as f32, a_o);
            layer_over(&mut out, cr as f32, cg as f32, cb as f32, a_s);
            layer_over(&mut out, cr as f32, cg as f32, cb as f32, a_d);
            let alpha = out[3];
            if alpha <= 0.0 {
                continue;
            }
            let i = (py * n + px) * 4;
            // premultiplied BGRA
            bgra[i] = (out[2] * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[i + 1] = (out[1] * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[i + 2] = (out[0] * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[i + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    OverlayRaster {
        size: n as u32,
        bgra,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crosshair::{CROSSHAIR_SHAPES, active_crosshair_config, build_presets, create_default_crosshair, shape_base};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static N: AtomicUsize = AtomicUsize::new(0);

    fn dot_white() -> CrosshairConfig {
        let mut c = create_default_crosshair();
        c.selected_id = "ch-dot-white".to_string();
        active_crosshair_config(&c)
    }

    fn opaque_pixels(r: &OverlayRaster) -> usize {
        r.bgra.chunks(4).filter(|p| p[3] > 0).count()
    }

    #[test]
    fn dot_white_is_white_in_the_center_and_empty_at_the_edges() {
        let r = render_crosshair(&dot_white(), 101);
        let (b, g, rr, a) = r.pixel(50, 50);
        assert_eq!(a, 255, "center must be solid");
        assert_eq!((rr, g, b), (255, 255, 255));
        assert_eq!(r.pixel(0, 0).3, 0);
        assert_eq!(r.pixel(100, 100).3, 0);
        let lit = opaque_pixels(&r);
        assert!(lit > 2 && lit < 400, "dot should cover a small circle, got {lit} px");
    }

    #[test]
    fn opacity_changes_alpha_not_colour() {
        let mut cfg = dot_white();
        cfg.dot_size = 10.0;
        cfg.outline = false;
        cfg.opacity = 0.5;
        let r = render_crosshair(&cfg, 81);
        let (_, _, _, a) = r.pixel(40, 40);
        assert!((126..=130).contains(&a), "alpha was {a}");
        // premultiplied: colour channels must not exceed alpha
        let (b, g, rr, a) = r.pixel(40, 40);
        assert!(rr <= a && g <= a && b <= a);
    }

    #[test]
    fn outline_and_dot_opacity_change_only_their_part() {
        use crate::types::CrosshairShape;
        // Plus with a center dot: dot opacity 0 hides the dot but keeps the arms.
        let mut cfg = shape_base(CrosshairShape::Plus);
        cfg.color = "#ffffff".to_string();
        cfg.outline = false;
        cfg.dot = true;
        cfg.dot_size = 10.0;
        cfg.gap = 8.0;
        cfg.dot_opacity = 0.0;
        let r = render_crosshair(&cfg, 201);
        assert_eq!(r.pixel(100, 100).3, 0, "center dot should be hidden");
        assert!(r.pixel(94, 100).3 > 200, "arm should stay solid");
        cfg.dot_opacity = 1.0;
        let full = render_crosshair(&cfg, 201);
        assert_eq!(full.pixel(100, 100).3, 255, "center dot should be solid again");

        // Black dot with a white outline: outline opacity 0 hides the white edge.
        let mut d = shape_base(CrosshairShape::Dot);
        d.dot_size = 8.0;
        d.color = "#000000".to_string();
        d.outline = true;
        d.outline_thickness = 1.5;
        d.outline_opacity = 0.0;
        let no_edge = render_crosshair(&d, 401);
        assert!(no_edge.pixel(200, 200).3 > 200);
        assert!(
            no_edge.bgra.chunks(4).filter(|p| p[3] > 10).all(|p| p[2] < 50),
            "outline must be hidden when its opacity is 0"
        );
        d.outline_opacity = 0.5;
        let half_edge = render_crosshair(&d, 401);
        d.outline_opacity = 1.0;
        let full_edge = render_crosshair(&d, 401);
        // Sample the white outline ring just outside the black dot.
        let edge_alpha = |r: &OverlayRaster| (205..=209).map(|x| r.pixel(x, 200).3).max().unwrap_or(0);
        assert!(edge_alpha(&half_edge) > edge_alpha(&no_edge), "half edge {} vs no edge {}", edge_alpha(&half_edge), edge_alpha(&no_edge));
        assert!(edge_alpha(&full_edge) > edge_alpha(&half_edge), "full edge {} vs half edge {}", edge_alpha(&full_edge), edge_alpha(&half_edge));
    }

    #[test]
    fn zero_opacity_hides_the_whole_crosshair() {
        let mut cfg = dot_white();
        cfg.opacity = 0.0;
        let r = render_crosshair(&cfg, 101);
        assert!(r.bgra.iter().all(|&v| v == 0));
    }

    #[test]
    fn black_dot_gets_a_white_outline() {
        let mut cfg = dot_white();
        cfg.dot_size = 8.0;
        cfg.color = "#000000".to_string();
        cfg.outline = true;
        cfg.outline_thickness = 1.5;
        let r = render_crosshair(&cfg, 401);
        assert_eq!(r.pixel(200, 200).3, 255);
        // A pixel just outside the black dot is white from the outline.
        let mut found_white_edge = false;
        for x in 200..220 {
            let (b, g, rr, a) = r.pixel(x, 200);
            if a > 128 && rr > 200 && g > 200 && b > 200 {
                found_white_edge = true;
                break;
            }
        }
        assert!(found_white_edge, "outline must be visible around a black dot");
    }

    #[test]
    fn rotation_and_scale_change_the_image() {
        let mut plus = shape_base(crate::types::CrosshairShape::Plus);
        plus.color = "#ffffff".to_string();
        let normal = render_crosshair(&plus, 101);
        plus.rotation = 45.0;
        let rotated = render_crosshair(&plus, 101);
        assert_ne!(normal.bgra, rotated.bgra);
        // 45 degrees turns the plus into an X: the vertical arm goes dark and a diagonal lights up.
        assert!(normal.pixel(50, 53).3 > 0);
        assert_eq!(rotated.pixel(50, 53).3, 0);
        assert!(rotated.pixel(52, 52).3 > 0);
        plus.rotation = 0.0;
        plus.scale = 2.0;
        let bigger = render_crosshair(&plus, 101);
        assert!(opaque_pixels(&bigger) > opaque_pixels(&normal));
    }

    #[test]
    fn every_shape_and_every_preset_draws_something() {
        for (shape, _) in CROSSHAIR_SHAPES {
            let mut cfg = shape_base(shape);
            cfg.color = "#ffffff".to_string();
            let r = render_crosshair(&cfg, 101);
            assert!(opaque_pixels(&r) > 2, "{shape:?} drew nothing");
        }
        for p in build_presets() {
            let r = render_crosshair(&p.config, 101);
            assert!(opaque_pixels(&r) > 2, "preset {} drew nothing", p.name);
        }
    }

    #[test]
    fn low_opacity_stays_faint() {
        let mut cfg = dot_white();
        cfg.shape = crate::types::CrosshairShape::Dot;
        cfg.opacity = 0.1;
        let r = render_crosshair(&cfg, 64);
        assert!(r.bgra.iter().all(|&v| v <= 56));
        assert!(r.bgra.iter().any(|&v| v > 0));
        let _ = N.fetch_add(1, Ordering::Relaxed);
    }
}
