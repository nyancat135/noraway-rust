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

/// Hotspot centre and size in percent of the picture box: (left%, top%, width%, height%, is_rect).
/// The pictures are 1184 x 880 (aspect 1.345). Hotspots sit on the real buttons of each picture.
pub fn hotspot(layout: BindTab, b: PadButton) -> (f32, f32, f32, f32, bool) {
    const XBOX: [(f32, f32, f32, f32, bool); 16] = [
        (71.2, 41.7, 6.4, 8.6, false),   // a
        (75.3, 35.5, 6.4, 8.6, false),   // b
        (64.6, 34.7, 6.4, 8.6, false),   // x
        (70.9, 27.3, 6.4, 8.6, false),   // y
        (35.2, 18.0, 12.0, 5.6, true),   // lb
        (64.8, 18.0, 12.0, 5.6, true),   // rb
        (25.2, 16.6, 11.5, 5.6, true),   // lt
        (74.8, 16.6, 11.5, 5.6, true),   // rt
        (43.7, 34.7, 5.6, 7.5, false),   // back
        (55.7, 34.9, 5.6, 7.5, false),   // start
        (29.3, 32.7, 11.5, 15.5, false), // ls
        (60.4, 50.2, 11.5, 15.5, false), // rs
        (40.6, 46.4, 5.2, 7.0, false),   // up
        (40.6, 56.8, 5.2, 7.0, false),   // down
        (36.9, 51.6, 5.6, 6.2, false),   // left
        (44.4, 51.6, 5.6, 6.2, false),   // right
    ];
    const PLAYSTATION: [(f32, f32, f32, f32, bool); 16] = [
        (72.6, 46.6, 6.4, 8.6, false),
        (77.9, 39.4, 6.4, 8.6, false),
        (67.3, 39.2, 6.4, 8.6, false),
        (73.1, 32.0, 6.4, 8.6, false),
        (32.0, 22.0, 12.0, 4.8, true),
        (68.0, 22.0, 12.0, 4.8, true),
        (25.5, 20.2, 11.0, 4.8, true),
        (74.5, 20.2, 11.0, 4.8, true),
        (34.9, 28.4, 4.4, 6.0, false),
        (66.1, 28.4, 4.4, 6.0, false),
        (39.0, 54.0, 11.5, 15.5, false),
        (61.7, 53.6, 11.5, 15.5, false),
        (28.1, 30.7, 5.4, 7.3, false),
        (28.1, 43.8, 5.4, 7.3, false),
        (23.9, 38.9, 6.2, 7.0, false),
        (32.3, 38.9, 6.2, 7.0, false),
    ];
    const SWITCH: [(f32, f32, f32, f32, bool); 16] = [
        (74.7, 42.3, 6.4, 8.6, false),
        (80.1, 34.1, 6.4, 8.6, false),
        (69.0, 33.8, 6.4, 8.6, false),
        (74.3, 26.4, 6.4, 8.6, false),
        (32.1, 16.8, 12.0, 5.0, true),
        (68.4, 16.8, 12.0, 5.0, true),
        (24.1, 15.0, 11.0, 5.0, true),
        (76.0, 15.0, 11.0, 5.0, true),
        (40.7, 32.6, 4.8, 6.4, false),
        (65.8, 23.9, 4.8, 6.4, false),
        (25.1, 32.2, 11.5, 15.5, false),
        (61.5, 50.8, 11.5, 15.5, false),
        (36.7, 46.0, 5.4, 7.3, false),
        (36.7, 56.5, 5.4, 7.3, false),
        (33.0, 51.4, 6.2, 7.0, false),
        (40.6, 51.4, 6.2, 7.0, false),
    ];
    let i = idx(b);
    match layout {
        BindTab::Playstation => PLAYSTATION[i],
        BindTab::Switch => SWITCH[i],
        _ => XBOX[i],
    }
}
