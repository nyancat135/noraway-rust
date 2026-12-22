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
