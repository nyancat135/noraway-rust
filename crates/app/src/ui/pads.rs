//! Controller picture data: button labels, friendly names and hotspot
//! positions, copied from the Electron app (GamepadDiagram.tsx).
//! Pictures are the original Noraway artwork (free to use).

use noraway_core::types::{BindTab, PadButton};

pub const PICTURE_XBOX: &str = "pads/pad-xbox.webp";
pub const PICTURE_PLAYSTATION: &str = "pads/pad-playstation.webp";
pub const PICTURE_SWITCH: &str = "pads/pad-switch.webp";

/// Order in which hotspots are drawn (top to bottom, left to right).
pub const ORDER: [PadButton; 16] = [
    PadButton::Lt,
    PadButton::Rt,
    PadButton::Lb,
    PadButton::Rb,
    PadButton::Up,
    PadButton::Down,
    PadButton::Left,
    PadButton::Right,
    PadButton::Y,
    PadButton::X,
    PadButton::B,
    PadButton::A,
    PadButton::Back,
    PadButton::Start,
    PadButton::Ls,
    PadButton::Rs,
];

fn idx(b: PadButton) -> usize {
    PadButton::ALL.iter().position(|x| *x == b).unwrap_or(0)
}

/// Picture for a layout tab (the "All binds" tab shows the Xbox picture).
pub fn picture(layout: BindTab) -> &'static str {
    match layout {
        BindTab::Playstation => PICTURE_PLAYSTATION,
        BindTab::Switch => PICTURE_SWITCH,
        _ => PICTURE_XBOX,
    }
}

pub fn layout_title(layout: BindTab) -> &'static str {
    match layout {
        BindTab::Playstation => "PlayStation",
        BindTab::Switch => "Switch",
        _ => "Xbox",
    }
}

/// Label shown on the picture and in the selected chip.
pub fn btn_label(layout: BindTab, b: PadButton) -> &'static str {
    const XBOX: [&str; 16] = [
        "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Back", "Start", "LS", "RS", "Up", "Down", "Left", "Right",
    ];
    const PLAYSTATION: [&str; 16] = [
        "✕", "○", "□", "△", "L1", "R1", "L2", "R2", "Create", "Options", "L3", "R3", "Up", "Down", "Left", "Right",
    ];
    const SWITCH: [&str; 16] = [
        "B", "A", "Y", "X", "L", "R", "ZL", "ZR", "−", "+", "L", "R", "Up", "Down", "Left", "Right",
    ];
    let i = idx(b);
    match layout {
        BindTab::Playstation => PLAYSTATION[i],
        BindTab::Switch => SWITCH[i],
        _ => XBOX[i],
    }
}

/// Friendly name of a button across layouts (for the "All binds" table and toasts).
pub fn name(layout: BindTab, b: PadButton) -> &'static str {
    const CROSS: [&str; 16] = [
        "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Share", "Options", "L3", "R3",
        "D-pad up", "D-pad down", "D-pad left", "D-pad right",
    ];
    const XBOX: [&str; 16] = [
        "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Back", "Start", "LS", "RS", "D-pad up", "D-pad down",
        "D-pad left", "D-pad right",
    ];
    const SWITCH: [&str; 16] = [
        "B", "A", "Y", "X", "L", "R", "ZL", "ZR", "−", "+", "L", "R", "D-pad up", "D-pad down", "D-pad left",
        "D-pad right",
    ];
    let i = idx(b);
    match layout {
        BindTab::Playstation => CROSS[i],
        BindTab::Switch => SWITCH[i],
        _ => XBOX[i],
    }
}

/// Hotspot centre and size in percent of the picture box: (centre-x%, centre-y%, width%, height%, is_rect).
/// The pictures are 640 x 475 (aspect 1.347). The centres are measured on the
/// real buttons of each picture (see `hotspot` below for the left/top box).
const XBOX_BOXES: [(f32, f32, f32, f32, bool); 16] = [
    (70.4, 41.2, 6.6, 8.8, false), // a
    (75.2, 34.6, 6.4, 8.6, false), // b
    (65.3, 34.6, 6.4, 8.6, false), // x
    (70.4, 27.4, 6.4, 8.6, false), // y
    (33.8, 17.3, 9.0, 5.6, true),  // lb
    (65.0, 17.3, 9.0, 5.6, true),  // rb
    (26.8, 16.6, 6.5, 5.2, true),  // lt
    (73.2, 16.6, 6.5, 5.2, true),  // rt
    (43.6, 34.6, 5.6, 7.0, false), // back
    (55.7, 34.6, 5.6, 7.0, false), // start
    (29.2, 33.2, 11.0, 15.0, false), // ls
    (60.4, 50.0, 11.0, 15.0, false), // rs
    (40.5, 45.7, 5.0, 6.2, false), // up
    (40.5, 56.3, 5.0, 6.2, false), // down
    (36.2, 50.8, 5.0, 6.2, false), // left
    (44.8, 50.8, 5.0, 6.2, false), // right
];
const PLAYSTATION_BOXES: [(f32, f32, f32, f32, bool); 16] = [
    (72.5, 45.8, 6.2, 8.4, false),
    (77.9, 38.2, 6.2, 8.4, false),
    (67.3, 38.2, 6.2, 8.4, false),
    (72.5, 31.0, 6.2, 8.4, false),
    (29.8, 22.6, 8.5, 4.6, true),
    (70.0, 22.6, 8.5, 4.6, true),
    (24.0, 22.0, 6.0, 4.6, true),
    (75.8, 22.0, 6.0, 4.6, true),
    (34.8, 29.0, 4.6, 5.6, false),
    (65.4, 29.0, 4.6, 5.6, false),
    (39.2, 53.5, 11.0, 15.0, false),
    (61.2, 53.2, 11.0, 15.0, false),
    (27.9, 33.2, 4.8, 6.2, false),
    (27.9, 44.0, 4.8, 6.2, false),
    (23.7, 38.3, 4.8, 6.2, false),
    (32.1, 38.3, 4.8, 6.2, false),
];
const SWITCH_BOXES: [(f32, f32, f32, f32, bool); 16] = [
    (74.2, 40.7, 6.2, 8.4, false),
    (79.4, 33.0, 6.2, 8.4, false),
    (69.0, 33.0, 6.2, 8.4, false),
    (74.2, 26.3, 6.2, 8.4, false),
    (29.6, 16.4, 8.0, 5.0, true),
    (68.4, 16.4, 8.0, 5.0, true),
    (23.8, 15.8, 5.5, 5.0, true),
    (73.8, 15.8, 5.5, 5.0, true),
    (40.7, 32.3, 5.2, 6.0, false),
    (65.7, 23.7, 4.6, 6.4, false),
    (26.0, 32.0, 11.0, 15.0, false),
    (61.7, 50.5, 11.0, 15.0, false),
    (36.9, 45.5, 4.8, 6.2, false),
    (36.9, 56.3, 4.8, 6.2, false),
    (32.9, 50.5, 4.8, 6.2, false),
    (40.9, 50.5, 4.8, 6.2, false),
];

/// Hotspot box in percent of the picture box: (left%, top%, width%, height%, is_rect).
/// The label sits on the centre of the real button.
pub fn hotspot(layout: BindTab, b: PadButton) -> (f32, f32, f32, f32, bool) {
    let i = idx(b);
    let (cx, cy, w, h, rect) = match layout {
        BindTab::Playstation => PLAYSTATION_BOXES[i],
        BindTab::Switch => SWITCH_BOXES[i],
        _ => XBOX_BOXES[i],
    };
    (cx - w / 2.0, cy - h / 2.0, w, h, rect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hotspot_stays_inside_the_picture() {
        for layout in [BindTab::Xbox, BindTab::Playstation, BindTab::Switch] {
            for b in PadButton::ALL {
                let (x, y, w, h, _) = hotspot(layout, b);
                assert!(x >= 0.0 && y >= 0.0, "{layout:?} {b:?} starts outside: {x},{y}");
                assert!(x + w <= 100.0, "{layout:?} {b:?} ends right of the picture");
                assert!(y + h <= 100.0, "{layout:?} {b:?} ends below the picture");
                assert!(w > 0.0 && h > 0.0);
            }
        }
    }
}
