//! Window icon for the main Noraway window.
//!
//! The Noraway icon (`assets/noraway.ico`) is built into the exe as resource
//! ID 1 by `build.rs`. GPUI's Windows backend loads resource ID 1 for the
//! window class; this also sets the big and small window icons directly, so
//! the title bar, taskbar button and Alt+Tab show it while the app runs.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON,
    SM_CXSMICON, SM_CYICON, SM_CYSMICON, SendMessageW, WM_SETICON,
};
use windows::core::PCWSTR;

/// Resource ID of the icon in `crates/app/noraway.rc`.
const ICON_RESOURCE_ID: usize = 1;

/// Set the Noraway icon on the main window (title bar, taskbar, Alt+Tab).
pub fn set_window_icon(hwnd: isize) {
    let window = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let big_w = GetSystemMetrics(SM_CXICON).max(32);
        let big_h = GetSystemMetrics(SM_CYICON).max(32);
        let small_w = GetSystemMetrics(SM_CXSMICON).max(16);
        let small_h = GetSystemMetrics(SM_CYSMICON).max(16);
        let load = |w: i32, h: i32| {
            LoadImageW(
                Some(module.into()),
                PCWSTR(ICON_RESOURCE_ID as _),
                IMAGE_ICON,
                w,
                h,
                LR_DEFAULTCOLOR,
            )
        };
        if let Ok(handle) = load(big_w, big_h) {
            SendMessageW(
                window,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(handle.0 as isize)),
            );
        }
        if let Ok(handle) = load(small_w, small_h) {
            SendMessageW(
                window,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(handle.0 as isize)),
            );
        }
    }
}
