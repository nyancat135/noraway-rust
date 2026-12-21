//! Platform layer: Windows uses real Win32 code, other systems get a stub so
//! the UI can still be built and looked at on Linux or macOS.

#[cfg(windows)]
pub mod win;
#[cfg(not(windows))]
pub mod stub;

#[cfg(windows)]
pub fn start_runtime() -> crate::runtime::Runtime {
    win::start_runtime()
}

#[cfg(not(windows))]
pub fn start_runtime() -> crate::runtime::Runtime {
    stub::start_runtime()
}
