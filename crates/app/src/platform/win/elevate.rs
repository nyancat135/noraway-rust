//! Windows administrator check and UAC relaunch.
//!
//! Noraway asks Windows for higher rights with the normal UAC prompt. The user
//! can allow it or cancel it. A cancelled prompt leaves the current app running
//! as a normal user.
//!
//! `relaunch_elevated` must run on a worker thread, never inside the window's
//! message handler. The prompt is modal and the shell pumps Windows messages
//! while it waits. Running it inside the message handler re-enters the window
//! procedure while the UI state is borrowed and crashes the app.

use std::ffi::c_void;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{
    IsUserAnAdmin, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOZONECHECKS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

/// What one "runas" request returned, before it is classified.
#[derive(Clone, Copy, Debug)]
pub struct ElevationAttempt {
    /// True when Windows accepted the request and the elevated copy started.
    pub ok: bool,
    /// Windows last-error code when `ok` is false (1223 = the user cancelled).
    pub last_error: u32,
}

/// True when this process already runs with administrator rights.
///
/// The token elevation flag is the primary check (it is true for an elevated
/// admin token and false for a normal or UAC-filtered token). If Windows does
/// not answer that query, fall back to the shell's admin check.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_ok() {
            let mut elevation = TOKEN_ELEVATION::default();
            let mut size = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut elevation as *mut TOKEN_ELEVATION as *mut c_void),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            )
            .is_ok();
            let _ = CloseHandle(token);
            if ok {
                return elevation.TokenIsElevated != 0;
            }
        }
        IsUserAnAdmin().as_bool()
    }
}

/// Ask Windows to start a new Noraway process as administrator.
///
/// Runs the normal Windows UAC question. The `NO_UI` flag stops the shell from
/// showing its own error box over the app; the UAC question still shows.
/// `NOZONECHECKS` stops the white "Open File - Security Warning" box for a
/// downloaded exe the person is already running. `Ok(attempt)` carries what
/// Windows answered: allowed, cancelled, or another error code. The caller
/// must quit this copy only when the answer was allowed.
///
/// Call this on a worker thread, not on the UI thread.
pub fn relaunch_elevated() -> Result<ElevationAttempt, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Could not find the Noraway program ({e})."))?;
    let mut wide: Vec<u16> = exe.as_os_str().encode_wide().collect();
    wide.push(0);

    // A worker thread has no COM apartment yet. The "runas" verb wants an STA
    // thread; a "already initialized" answer is harmless.
    let com_ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOZONECHECKS;
    info.lpVerb = w!("runas");
    info.lpFile = PCWSTR(wide.as_ptr());
    info.lpParameters = PCWSTR::null();
    info.lpDirectory = PCWSTR::null();
    info.nShow = SW_SHOWNORMAL.0;

    let ok = unsafe { ShellExecuteExW(&mut info) }.is_ok();
    let last_error = if ok { 0 } else { unsafe { GetLastError().0 } };
    if com_ok {
        unsafe {
            CoUninitialize();
        }
    }
    Ok(ElevationAttempt { ok, last_error })
}
