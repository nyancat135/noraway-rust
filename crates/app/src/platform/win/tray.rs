//! Windows system tray icon for Noraway.
//!
//! The icon lives in a hidden top-level window with its own message loop on a
//! small background thread. Left click (or double click) brings the main
//! Noraway window back. Right click opens a small menu: "Open Noraway" and
//! "Exit Noraway". Exit sets a flag that the UI polls, so the whole app can
//! close cleanly and put the optimizer values back first.
//!
//! The main window itself is still owned by GPUI. This module only hides and
//! shows it with `ShowWindow`, which Windows allows from any thread.

use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::Mutex;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    ExtractIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CS_DBLCLKS, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, HICON, IDI_APPLICATION, LoadIconW, MF_STRING, MSG, PostMessageW,
    PostQuitMessage, RegisterClassExW, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW, TrackPopupMenu,
    TranslateMessage, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW,
};
use windows::core::PCWSTR;

const TRAY_ICON_ID: u32 = 1;
/// Private message the notification area sends to the tray window.
const CALLBACK_MESSAGE: u32 = WM_APP + 1;
const MENU_OPEN: usize = 1;
const MENU_EXIT: usize = 2;
const TRAY_CLASS: &str = "NorawayTrayWindow";

/// HWND of the GPUI main window (0 until the UI attaches it).
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
/// HWND of the hidden tray window (0 while the tray is not running).
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
/// True after the user picked "Exit Noraway" in the tray menu.
static EXIT_REQUESTED: AtomicBool = AtomicBool::new(false);
/// True while the tray thread is alive, so `start` can be called twice safely.
static STARTED: AtomicBool = AtomicBool::new(false);
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn hwnd_from_raw(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

/// Remember the main Noraway window so the tray can hide and show it.
pub fn attach_window(hwnd: isize) {
    MAIN_HWND.store(hwnd, Ordering::SeqCst);
}

/// Hide the main window (close to tray).
pub fn hide_main_window() {
    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = ShowWindow(hwnd_from_raw(raw), SW_HIDE);
        }
    }
}

/// Bring the main window back to the screen and give it focus.
pub fn show_main_window() {
    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let hwnd = hwnd_from_raw(raw);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// True once after the user picked "Exit Noraway". The UI then quits the app.
pub fn take_exit_request() -> bool {
    EXIT_REQUESTED.swap(false, Ordering::SeqCst)
}

/// Icon for the tray: the Noraway exe icon when Windows has one, else the
/// standard application icon.
fn tray_icon() -> HICON {
    unsafe {
        if let Ok(exe) = std::env::current_exe() {
            let path = wide(&exe.to_string_lossy());
            let icon = ExtractIconW(None, PCWSTR(path.as_ptr()), 0);
            if !icon.0.is_null() {
                return icon;
            }
        }
        LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
    }
}

fn notify_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = TRAY_ICON_ID;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = CALLBACK_MESSAGE;
    data.hIcon = tray_icon();
    let tip: Vec<u16> = "Noraway".encode_utf16().collect();
    for (i, ch) in tip.iter().take(data.szTip.len() - 1).enumerate() {
        data.szTip[i] = *ch;
    }
    data
}

/// Right-click menu with Open and Exit.
unsafe fn show_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let open = wide("Open Noraway");
    let exit = wide("Exit Noraway");
    let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN, PCWSTR(open.as_ptr()));
    let _ = AppendMenuW(menu, MF_STRING, MENU_EXIT, PCWSTR(exit.as_ptr()));
    let mut point = POINT::default();
    let _ = GetCursorPos(&mut point);
    // Windows needs the owner in the foreground, else the menu stays open
    // when the user clicks somewhere else.
    let _ = SetForegroundWindow(hwnd);
    let flags = TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RETURNCMD | TPM_NONOTIFY;
    let command = TrackPopupMenu(menu, flags, point.x, point.y, None, hwnd, None).0;
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    match command as usize {
        MENU_OPEN => show_main_window(),
        MENU_EXIT => {
            EXIT_REQUESTED.store(true, Ordering::SeqCst);
        }
        _ => {}
    }
}

unsafe extern "system" fn tray_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        CALLBACK_MESSAGE => {
            match lparam.0 as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => show_main_window(),
                WM_RBUTTONUP => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let data = notify_data(hwnd);
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn create_tray_window() -> Result<HWND, String> {
    let module = GetModuleHandleW(None).map_err(|e| format!("Windows could not load the app module ({e})."))?;
    let class = wide(TRAY_CLASS);
    let class_w = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: module.into(),
        lpszClassName: PCWSTR(class.as_ptr()),
        ..Default::default()
    };
    if RegisterClassExW(&class_w) == 0 {
        return Err("Windows could not register the tray window class.".to_string());
    }
    let title = wide("Noraway tray");
    CreateWindowExW(
        WINDOW_EX_STYLE(0),
        PCWSTR(class.as_ptr()),
        PCWSTR(title.as_ptr()),
        WINDOW_STYLE(0),
        0,
        0,
        0,
        0,
        None,
        None,
        Some(module.into()),
        None,
    )
    .map_err(|e| format!("Windows could not create the tray window ({e})."))
}

fn run_tray(tx: SyncSender<Result<(), String>>) {
    let hwnd = match unsafe { create_tray_window() } {
        Ok(hwnd) => hwnd,
        Err(err) => {
            let _ = tx.send(Err(err));
            return;
        }
    };
    TRAY_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
    let data = notify_data(hwnd);
    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data).as_bool() };
    if !added {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        TRAY_HWND.store(0, Ordering::SeqCst);
        let _ = tx.send(Err("Windows did not accept the Noraway tray icon.".to_string()));
        return;
    }
    let _ = tx.send(Ok(()));
    unsafe {
        let mut msg = MSG::default();
        // GetMessageW returns 0 for WM_QUIT and -1 on an error.
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    TRAY_HWND.store(0, Ordering::SeqCst);
    STARTED.store(false, Ordering::SeqCst);
}

/// Add the Noraway icon to the Windows notification area. Safe to call more
/// than once: the second call does nothing and returns `Ok(())`.
pub fn start() -> Result<(), String> {
    if STARTED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);
    let handle = match thread::Builder::new().name("noraway-tray".to_string()).spawn(move || run_tray(tx)) {
        Ok(handle) => handle,
        Err(err) => {
            STARTED.store(false, Ordering::SeqCst);
            return Err(format!("Could not start the tray icon thread ({err})."));
        }
    };
    match rx.recv() {
        Ok(Ok(())) => {
            if let Ok(mut slot) = THREAD.lock() {
                *slot = Some(handle);
            }
            Ok(())
        }
        Ok(Err(err)) => {
            STARTED.store(false, Ordering::SeqCst);
            let _ = handle.join();
            Err(err)
        }
        Err(_) => {
            STARTED.store(false, Ordering::SeqCst);
            let _ = handle.join();
            Err("The tray icon stopped before it was ready.".to_string())
        }
    }
}

/// Remove the icon and end the tray thread. Safe to call when the tray is
/// not running and safe to call more than once.
pub fn stop() {
    if !STARTED.load(Ordering::SeqCst) {
        return;
    }
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd_from_raw(raw)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    let handle = THREAD.lock().ok().and_then(|mut slot| slot.take());
    if let Some(handle) = handle {
        let _ = handle.join();
    }
    EXIT_REQUESTED.store(false, Ordering::SeqCst);
}
