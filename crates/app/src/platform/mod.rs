//! Platform layer: Windows uses real Win32 code, Linux uses uinput + evdev,
//! other systems get a stub so the UI can still be built and looked at.

#[cfg(windows)]
pub mod win;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(not(any(windows, target_os = "linux")))]
pub mod stub;

#[cfg(windows)]
pub fn start_runtime() -> crate::runtime::Runtime {
    win::start_runtime()
}

#[cfg(target_os = "linux")]
pub fn start_runtime() -> crate::runtime::Runtime {
    linux::start_runtime()
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn start_runtime() -> crate::runtime::Runtime {
    stub::start_runtime()
}

/// True when this build can show the live crosshair overlay over other apps.
/// Windows uses a raw Win32 layered window. The Linux desktop build shows the
/// preview only and says so on screen.
pub fn overlay_supported() -> bool {
    cfg!(windows)
}

/// Number of monitors the overlay can use (0 = primary, 1 = second, ...).
#[cfg(windows)]
pub fn monitor_count() -> usize {
    win::overlay::monitor_count()
}
#[cfg(not(windows))]
pub fn monitor_count() -> usize {
    1
}

/// Read the PC readiness values (read-only). Other systems report unsupported.
#[cfg(windows)]
pub fn readiness() -> noraway_core::readiness::ReadinessInput {
    win::readiness::read_input()
}
#[cfg(not(windows))]
pub fn readiness() -> noraway_core::readiness::ReadinessInput {
    noraway_core::readiness::ReadinessInput::default()
}

/// Today's local day text ("YYYY-MM-DD") for the play-time counter.
#[cfg(windows)]
pub fn local_day() -> String {
    win::sysload::local_day()
}
#[cfg(not(windows))]
pub fn local_day() -> String {
    // Non-Windows builds use the UTC day: game detection (which feeds the
    // counter) is in the Windows build only.
    noraway_core::tools::utc_today()
}

/// Read-only system numbers (CPU load, memory, uptime) for the Tools tab.
#[cfg(windows)]
pub fn system_snapshot() -> noraway_core::tools::SystemSnapshot {
    win::sysload::snapshot()
}
#[cfg(target_os = "linux")]
pub fn system_snapshot() -> noraway_core::tools::SystemSnapshot {
    linux::sysload::snapshot()
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn system_snapshot() -> noraway_core::tools::SystemSnapshot {
    noraway_core::tools::SystemSnapshot::default()
}

/// True when this build can see which of the optimizer games run (Windows).
#[cfg(windows)]
pub fn game_detection_supported() -> bool {
    true
}
#[cfg(not(windows))]
pub fn game_detection_supported() -> bool {
    false
}

// ---------- system tray and Start with Windows (Windows only) ----------

/// True when this build has a system tray icon.
#[cfg(windows)]
pub fn tray_supported() -> bool {
    true
}
#[cfg(not(windows))]
pub fn tray_supported() -> bool {
    false
}

/// Add the tray icon. Safe to call more than once.
#[cfg(windows)]
pub fn tray_start() -> Result<(), String> {
    win::tray::start()
}
#[cfg(not(windows))]
pub fn tray_start() -> Result<(), String> {
    Ok(())
}

/// Remember the main window handle so the tray can hide and show it.
#[cfg(windows)]
pub fn tray_attach_window(hwnd: isize) {
    win::tray::attach_window(hwnd);
}
#[cfg(not(windows))]
pub fn tray_attach_window(_hwnd: isize) {}

/// Hide the main window (close to tray).
#[cfg(windows)]
pub fn tray_hide() {
    win::tray::hide_main_window();
}
#[cfg(not(windows))]
pub fn tray_hide() {}

/// Bring the main window back from the tray.
#[cfg(windows)]
pub fn tray_show() {
    win::tray::show_main_window();
}
#[cfg(not(windows))]
pub fn tray_show() {}

/// True once after the user picked "Exit Noraway" in the tray menu.
#[cfg(windows)]
pub fn tray_take_exit() -> bool {
    win::tray::take_exit_request()
}
#[cfg(not(windows))]
pub fn tray_take_exit() -> bool {
    false
}

/// Remove the tray icon and stop the tray thread.
#[cfg(windows)]
pub fn tray_stop() {
    win::tray::stop();
}
#[cfg(not(windows))]
pub fn tray_stop() {}

/// True when this build can start Noraway with Windows.
#[cfg(windows)]
pub fn autostart_supported() -> bool {
    true
}
#[cfg(not(windows))]
pub fn autostart_supported() -> bool {
    false
}

/// Turn "Start with Windows" on or off.
#[cfg(windows)]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    win::autostart::set_enabled(enabled)
}
#[cfg(not(windows))]
pub fn set_autostart(_enabled: bool) -> Result<(), String> {
    Err("Start with Windows is for the Windows app only.".to_string())
}

/// True when the current user's Run value for Noraway exists.
#[cfg(windows)]
pub fn autostart_is_enabled() -> bool {
    win::autostart::is_enabled()
}
#[cfg(not(windows))]
pub fn autostart_is_enabled() -> bool {
    false
}
