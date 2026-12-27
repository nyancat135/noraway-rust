//! Ready-made crosshair gallery: 12 designs with a small picture preview.
//! One click loads a design into the custom crosshair editor and on the live
//! crosshair. Every design uses the existing shapes and settings, including
//! the whole-crosshair Opacity slider.

use crate::crosshair::shape_base;
use crate::types::{CrosshairConfig, CrosshairPreset, CrosshairShape};

/// Id prefix of gallery crosshairs, so they never clash with the 70 presets.
pub const GALLERY_ID_PREFIX: &str = "gal-";

const GREEN: &str = "#39ff88";
const WHITE: &str = "#ffffff";
const RED: &str = "#ff3b4e";
const CYAN: &str = "#22e6ff";
const PINK: &str = "#ff5fc8";
const YELLOW: &str = "#ffe14a";

fn design(
    id: &str,
    name: &str,
    shape: CrosshairShape,
    tweak: impl FnOnce(&mut CrosshairConfig),
) -> CrosshairPreset {
    let mut config = shape_base(shape);
    config.outline = true;
    config.outline_thickness = 1.0;
    config.opacity = 1.0;
    config.outline_opacity = 1.0;
    config.dot_opacity = 1.0;
    config.color = WHITE.to_string();
    config.rotation = 0.0;
    config.scale = 1.0;
    tweak(&mut config);
    CrosshairPreset {
        id: format!("{GALLERY_ID_PREFIX}{id}"),
        name: name.to_string(),
        config,
    }
}

/// The 12 gallery crosshairs, in show order. All 10 existing shapes are used
/// and several designs use a lower whole-crosshair opacity.
pub fn build_gallery() -> Vec<CrosshairPreset> {
    vec![
        design("green-plus", "Classic green plus", CrosshairShape::Plus, |c| {
            c.color = GREEN.to_string();
            c.arm_top = 11.0;
            c.arm_bottom = 11.0;
            c.arm_left = 11.0;
            c.arm_right = 11.0;
            c.gap = 3.0;
            c.thickness = 2.0;
        }),
        design("white-dot", "Clean white dot", CrosshairShape::Dot, |c| {
            c.color = WHITE.to_string();
            c.dot_size = 5.0;
            c.thickness = 1.5;
            c.opacity = 0.95;
        }),
        design("red-cross", "Bold red cross", CrosshairShape::Cross, |c| {
            c.color = RED.to_string();
            c.arm_top = 16.0;
            c.arm_bottom = 16.0;
            c.arm_left = 16.0;
            c.arm_right = 16.0;
            c.thickness = 2.5;
            c.gap = 0.0;
        }),
        design("cyan-brackets", "Cyan brackets", CrosshairShape::Brackets, |c| {
            c.color = CYAN.to_string();
            c.arm_top = 9.0;
            c.arm_bottom = 9.0;
            c.arm_left = 9.0;
            c.arm_right = 9.0;
            c.gap = 2.0;
            c.thickness = 2.0;
            c.opacity = 0.9;
        }),
        design("pink-ring", "Soft pink ring", CrosshairShape::Circle, |c| {
            c.color = PINK.to_string();
            c.arm_top = 15.0;
            c.arm_bottom = 15.0;
            c.arm_left = 15.0;
            c.arm_right = 15.0;
            c.thickness = 2.0;
            c.scale = 1.05;
            c.opacity = 0.8;
        }),
        design("amber-chevron", "Amber chevron", CrosshairShape::Chevron, |c| {
            c.color = YELLOW.to_string();
            c.arm_top = 10.0;
            c.arm_bottom = 10.0;
            c.arm_left = 11.0;
            c.arm_right = 11.0;
            c.gap = 4.0;
            c.thickness = 2.5;
        }),
        design("faded-tee", "Faded white T", CrosshairShape::T, |c| {
            c.color = WHITE.to_string();
            c.arm_top = 12.0;
            c.arm_left = 12.0;
            c.arm_right = 12.0;
            c.gap = 2.0;
            c.thickness = 2.0;
            c.opacity = 0.6;
        }),
        design("ice-circle-dot", "Ice circle dot", CrosshairShape::CircleDot, |c| {
            c.color = CYAN.to_string();
            c.arm_top = 14.0;
            c.arm_bottom = 14.0;
            c.arm_left = 14.0;
            c.arm_right = 14.0;
            c.dot = true;
            c.dot_size = 3.0;
            c.thickness = 1.5;
            c.scale = 1.1;
            c.opacity = 0.95;
        }),
        design("pink-x", "Pink X mark", CrosshairShape::X, |c| {
            c.color = PINK.to_string();
            c.arm_top = 10.0;
            c.arm_bottom = 10.0;
            c.arm_left = 10.0;
            c.arm_right = 10.0;
            c.gap = 3.0;
            c.thickness = 2.5;
        }),
        design("ghost-triangle", "Ghost triangle", CrosshairShape::Triangle, |c| {
            c.color = WHITE.to_string();
            c.arm_top = 11.0;
            c.arm_bottom = 11.0;
            c.arm_left = 12.0;
            c.arm_right = 12.0;
            c.gap = 5.0;
            c.thickness = 2.0;
            c.opacity = 0.5;
            c.outline_opacity = 0.8;
        }),
        design("light-green-plus", "Light green plus", CrosshairShape::Plus, |c| {
            c.color = GREEN.to_string();
            c.arm_top = 8.0;
            c.arm_bottom = 8.0;
            c.arm_left = 8.0;
            c.arm_right = 8.0;
            c.gap = 5.0;
            c.thickness = 2.0;
            c.scale = 1.15;
            c.opacity = 0.45;
            c.outline_opacity = 0.55;
        }),
        design("tiny-yellow-dot", "Tiny yellow dot", CrosshairShape::Dot, |c| {
            c.color = YELLOW.to_string();
            c.dot_size = 3.0;
            c.thickness = 1.0;
        }),
    ]
}

/// One gallery crosshair by id.
pub fn gallery_item(id: &str) -> Option<CrosshairPreset> {
    build_gallery().into_iter().find(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crosshair::{CROSSHAIR_COLORS, OPACITY_LIMITS, is_hex_color};
    use crate::share::sanitize_crosshair;
    use std::collections::HashSet;

    #[test]
    fn gallery_has_ten_to_fifteen_unique_ready_made_crosshairs() {
        let list = build_gallery();
        assert!((10..=15).contains(&list.len()));
        let mut ids = HashSet::new();
        let mut shapes = HashSet::new();
        let mut translucent = 0;
        for item in &list {
            assert!(ids.insert(item.id.clone()), "duplicate id {}", item.id);
            assert!(item.id.starts_with(GALLERY_ID_PREFIX));
            assert!(!item.name.is_empty());
            assert!(!crate::crosshair::crosshair_preset(&item.id).is_some(), "id clashes with a preset");
            shapes.insert(item.config.shape);
            assert!(is_hex_color(&item.config.color));
            assert!(CROSSHAIR_COLORS.iter().any(|(_, _, hex)| *hex == item.config.color));
            assert!((OPACITY_LIMITS.0..=OPACITY_LIMITS.1).contains(&item.config.opacity));
            if item.config.opacity < 1.0 {
                translucent += 1;
            }
            // The values survive a share code unchanged, so nothing is out of range.
            assert_eq!(sanitize_crosshair(item.config.clone()), item.config, "{}", item.name);
        }
        assert_eq!(shapes.len(), 10, "gallery uses every existing shape");
        assert!(translucent >= 3, "gallery shows the whole-crosshair transparency slider");
        assert_eq!(gallery_item(&list[3].id).map(|g| g.id), Some(list[3].id.clone()));
        assert!(gallery_item("nope").is_none());
    }
}
