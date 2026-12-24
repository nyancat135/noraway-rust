//! Crosshair overlay window.
//!
//! GPUI's Windows backend does not give a layered, click-through, no-focus,
//! no-taskbar window, so this one small window is raw Win32 on its own thread:
//! WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE |
//! WS_EX_TOPMOST, painted with UpdateLayeredWindow from the anti-aliased
//! raster made by `noraway_core::crosshair_raster`, and hidden from screen
//! capture with SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE) where Windows
//! allows it (WDA_MONITOR as fallback, nothing on very old builds).

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use noraway_core::crosshair::default_custom_crosshair;
use noraway_core::crosshair_raster::render_crosshair;
use noraway_core::types::CrosshairConfig;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::core::BOOL;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetMonitorInfoW, HDC,
    HGDIOBJ, HMONITOR, MONITORINFO, ReleaseDC, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetSystemMetrics, HWND_TOPMOST,
    MA_NOACTIVATE, PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SetWindowDisplayAffinity, SetWindowPos, ShowWindow, TranslateMessage,
    ULW_ALPHA, UpdateLayeredWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_SETTINGCHANGE, WNDCLASSW, MSG, SM_CXSCREEN, SM_CYSCREEN,
};
use windows::core::{PCWSTR, w};

use crate::runtime::OverlayControl;

const WDA_EXCLUDEFROMCAPTURE: u32 = 0x11;
const WDA_MONITOR: u32 = 0x01;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const HTTRANSPARENT: i32 = -1;
const OVERLAY_PX: u32 = 400;

/// 0 = not set, 1 = WDA_EXCLUDEFROMCAPTURE, 2 = WDA_MONITOR (older builds)
pub static CAPTURE_AFFINITY: AtomicU32 = AtomicU32::new(0);

static DISPLAY_DIRTY: AtomicBool = AtomicBool::new(false);

enum OverlayMsg {
    Update(bool, CrosshairConfig, u32),
    Quit,
}

pub struct OverlayHandle {
    tx: Sender<OverlayMsg>,
}

impl Clone for OverlayHandle {
    fn clone(&self) -> Self {
        Self { tx: self.tx.clone() }
    }
}

impl OverlayControl for OverlayHandle {
    fn set_overlay(&self, enabled: bool, config: &CrosshairConfig, monitor: u32) {
        let _ = self.tx.send(OverlayMsg::Update(enabled, config.clone(), monitor));
    }
}

/// Bounds of all active monitors, in the order Windows lists them (0 = primary).
fn monitor_rects() -> Vec<RECT> {
    unsafe extern "system" fn collect(hmon: HMONITOR, _hdc: HDC, _rc: *mut RECT, data: LPARAM) -> BOOL {
        let rects = unsafe { &mut *(data.0 as *mut Vec<RECT>) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(hmon, &mut info) }.0 != 0 {
            rects.push(info.rcMonitor);
        }
        BOOL(1)
    }
    let mut rects: Vec<RECT> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut rects as *mut Vec<RECT> as isize));
    }
    rects
}

/// How many screens the overlay can be placed on (at least 1).
pub fn monitor_count() -> usize {
    monitor_rects().len().max(1)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            DISPLAY_DIRTY.store(true, Ordering::SeqCst);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn spawn_thread() -> OverlayHandle {
    let (tx, rx) = channel::<OverlayMsg>();
    let handle = OverlayHandle { tx };
    let _ = thread::Builder::new()
        .name("noraway-overlay".to_string())
        .spawn(move || run(rx));
    handle
}

fn run(rx: Receiver<OverlayMsg>) {
    unsafe {
        let hinstance = match GetModuleHandleW(None) {
            Ok(h) => h,
            Err(_) => return,
        };
        let class_name = w!("NorawayCrosshairOverlay");
        let wc = WNDCLASSW {
            style: Default::default(),
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance.into(),
            hIcon: Default::default(),
            hCursor: Default::default(),
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: class_name,
        };
        RegisterClassW(&wc);
        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST),
            class_name,
            w!("Noraway Crosshair"),
            WINDOW_STYLE(0x8000_0000), // WS_POPUP
            0,
            0,
            OVERLAY_PX as i32,
            OVERLAY_PX as i32,
            None,
            None,
            Some(hinstance.into()),
            None,
        ) {
            Ok(h) => h,
            Err(_) => return,
        };
        // Hide the overlay from screen capture where Windows allows it.
        if SetWindowDisplayAffinity(hwnd, windows::Win32::UI::WindowsAndMessaging::WINDOW_DISPLAY_AFFINITY(WDA_EXCLUDEFROMCAPTURE)).is_ok() {
            CAPTURE_AFFINITY.store(1, Ordering::SeqCst);
        } else if SetWindowDisplayAffinity(hwnd, windows::Win32::UI::WindowsAndMessaging::WINDOW_DISPLAY_AFFINITY(WDA_MONITOR)).is_ok() {
            CAPTURE_AFFINITY.store(2, Ordering::SeqCst);
        }
        let _ = ShowWindow(hwnd, SW_HIDE);

        let mut enabled = false;
        let mut config = default_custom_crosshair();
        let mut monitor: u32 = 0;
        let mut dirty = false;
        let mut quit = false;
        while !quit {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, Some(hwnd), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            while let Ok(m) = rx.try_recv() {
                match m {
                    OverlayMsg::Update(en, cfg, mon) => {
                        enabled = en;
                        config = cfg;
                        monitor = mon;
                        dirty = true;
                    }
                    OverlayMsg::Quit => quit = true,
                }
            }
            if DISPLAY_DIRTY.swap(false, Ordering::SeqCst) {
                dirty = true;
            }
            if dirty {
                dirty = false;
                apply(hwnd, enabled, &config, monitor);
            }
            thread::sleep(Duration::from_millis(25));
        }
        let _ = DestroyWindow(hwnd);
    }
}

fn apply(hwnd: HWND, enabled: bool, config: &CrosshairConfig, monitor: u32) {
    unsafe {
        if !enabled {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let box_px = OVERLAY_PX as i32;
        // Centre on the chosen screen; fall back to the primary screen when
        // that screen is gone (unplugged) or the saved index is too high.
        let rects = monitor_rects();
        let chosen = rects.get(monitor as usize).or_else(|| rects.first()).copied();
        let (x, y) = match chosen {
            Some(r) => (
                r.left + (r.right - r.left - box_px) / 2,
                r.top + (r.bottom - r.top - box_px) / 2,
            ),
            None => {
                let sw = GetSystemMetrics(SM_CXSCREEN);
                let sh = GetSystemMetrics(SM_CYSCREEN);
                ((sw - box_px) / 2, (sh - box_px) / 2)
            }
        };

        let raster = render_crosshair(config, OVERLAY_PX);
        if raster.bgra.len() != (OVERLAY_PX * OVERLAY_PX * 4) as usize {
            return;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: box_px,
                biHeight: -box_px, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: Default::default(),
        };
        let screen_dc = GetDC(None);
        let mut bits: *mut c_void = null_mut();
        let hbitmap = match CreateDIBSection(Some(screen_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(h) => h,
            Err(_) => {
                ReleaseDC(None, screen_dc);
                return;
            }
        };
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(hbitmap.0));
            ReleaseDC(None, screen_dc);
            return;
        }
        std::ptr::copy_nonoverlapping(raster.bgra.as_ptr(), bits as *mut u8, raster.bgra.len());
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(hbitmap.0));
            ReleaseDC(None, screen_dc);
            return;
        }
        let old = SelectObject(mem_dc, HGDIOBJ(hbitmap.0));
        let pt_dst = POINT { x, y };
        let size = windows::Win32::Foundation::SIZE { cx: box_px, cy: box_px };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            hwnd,
            Some(screen_dc),
            Some(&pt_dst),
            Some(&size),
            Some(mem_dc),
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(HGDIOBJ(hbitmap.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);

        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            box_px,
            box_px,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = RECT::default();
    }
}
