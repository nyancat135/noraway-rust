//! Shared logic of Noraway (Rust edition).
//!
//! This crate holds the data model, the crosshair presets and the optimizer
//! rules. It has no UI code and makes no Windows calls, so every part of it
//! can be unit tested on any system.

pub mod auto_profile;
pub mod clock;
pub mod covers;
pub mod crosshair;
pub mod crosshair_raster;
pub mod defaults;
pub mod device_tests;
pub mod diagnostics;
pub mod format;
pub mod gallery;
pub mod games;
pub mod games_catalog;
pub mod history;
pub mod keymap;
pub mod optimizer;
pub mod profiles;
pub mod readiness;
pub mod session;
pub mod share;
pub mod state;
pub mod theme;
pub mod tools;
pub mod transfer;
pub mod types;
pub mod update;
