//! Shared logic of Noraway (Rust edition).
//!
//! This crate holds the data model, the macro engine, the crosshair presets
//! and the optimizer rules. It has no UI code and makes no Windows calls, so
//! every part of it can be unit tested on any system.

pub mod crosshair;
pub mod crosshair_raster;
pub mod diagnostics;
pub mod engine;
pub mod format;
pub mod history;
pub mod host;
pub mod keymap;
pub mod optimizer;
pub mod presets;
pub mod profiles;
pub mod recorder;
pub mod share;
pub mod state;
pub mod theme;
pub mod transfer;
pub mod types;
pub mod update;
