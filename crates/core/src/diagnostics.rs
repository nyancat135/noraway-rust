//! Plain-text diagnostics report for bug reports.
//!
//! The app fills the inputs with real values (version, admin state, devices,
//! last update check result) and copies this text to the clipboard.

use crate::types::InputDevice;

/// Values shown in the report.
pub struct DiagnosticsInput<'a> {
    pub version: &'a str,
    pub os: &'a str,
    pub arch: &'a str,
    /// `None` = administrator rights are not used on this system.
    pub admin: Option<bool>,
    pub macros_enabled: bool,
    pub toggle_key: &'a str,
    pub input_source: &'a str,
    pub devices: &'a [InputDevice],
    pub update_status: &'a str,
    pub state_path: &'a str,
}

/// Build the report text. No secrets, no account data, no game data.
pub fn build_report(input: &DiagnosticsInput) -> String {
    let mut lines = Vec::new();
    lines.push("Noraway diagnostics".to_string());
    lines.push(format!("Version: {}", input.version));
    lines.push(format!("System: {} ({})", input.os, input.arch));
    let admin = match input.admin {
        Some(true) => "yes (running as administrator)",
        Some(false) => "no (normal user)",
        None => "not used on this system",
    };
    lines.push(format!("Admin rights: {admin}"));
    lines.push(format!("Macros enabled: {}", if input.macros_enabled { "yes" } else { "no" }));
    let toggle = if input.toggle_key.is_empty() {
        "off (F10 always stops all macros)".to_string()
    } else {
        format!("{} (F10 always stops all macros)", input.toggle_key)
    };
    lines.push(format!("Toggle macros key: {toggle}"));
    lines.push(format!("Input source: {}", input.input_source));
    lines.push(format!("Input devices: {}", input.devices.len()));
    for device in input.devices {
        lines.push(format!(
            "  - {}: {}{}",
            device.kind.label(),
            if device.name.trim().is_empty() { "(no name)" } else { device.name.trim() },
            if device.active { " [active]" } else { "" }
        ));
    }
    lines.push(format!("Update: {}", input.update_status));
    lines.push(format!("State file: {}", input.state_path));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::DeviceKind;

    #[test]
    fn report_has_every_section() {
        let devices = vec![
            InputDevice { index: 0, kind: DeviceKind::Mouse, name: "Logitech G Pro".to_string(), active: true },
            InputDevice { index: 1, kind: DeviceKind::Keyboard, name: "  ".to_string(), active: false },
        ];
        let report = build_report(&DiagnosticsInput {
            version: "0.2.26",
            os: "windows",
            arch: "x86_64",
            admin: Some(false),
            macros_enabled: true,
            toggle_key: "F9",
            input_source: "Raw Input",
            devices: &devices,
            update_status: "Up to date (0.2.26)",
            state_path: r"C:\Users\A\AppData\Roaming\Noraway\noraway-state.json",
        });
        assert!(report.contains("Version: 0.2.26"));
        assert!(report.contains("windows (x86_64)"));
        assert!(report.contains("Admin rights: no (normal user)"));
        assert!(report.contains("Toggle macros key: F9"));
        assert!(report.contains("MOUSE: Logitech G Pro [active]"));
        assert!(report.contains("KEYBOARD: (no name)"));
        assert!(report.contains("Update: Up to date (0.2.26)"));
        assert!(report.contains("State file:"));
    }

    #[test]
    fn no_devices_and_off_toggle_read_plainly() {
        let report = build_report(&DiagnosticsInput {
            version: "0.2.26",
            os: "linux",
            arch: "x86_64",
            admin: None,
            macros_enabled: false,
            toggle_key: "",
            input_source: "Raw Input",
            devices: &[],
            update_status: "Could not check: no internet",
            state_path: "/home/a/.config/Noraway/noraway-state.json",
        });
        assert!(report.contains("Input devices: 0"));
        assert!(report.contains("Admin rights: not used on this system"));
        assert!(report.contains("Toggle macros key: off"));
        assert!(report.contains("Could not check: no internet"));
    }
}
