//! Windows administrator check and UAC relaunch.
//!
//! Noraway asks Windows for higher rights with the normal UAC prompt. The user
//! can allow it or cancel it. A cancelled prompt leaves the current app running
//! as a normal user.

use std::ffi::c_void;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

const ERROR_CANCELLED: u32 = 1223;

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
/// `Ok(())` means the user allowed the UAC prompt and the elevated copy is
/// starting. The caller must quit this copy. `Err("cancelled")` means the user
/// said no; `Err(text)` describes another failure.
pub fn relaunch_elevated() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Could not find the Noraway program ({e})."))?;
    let mut wide: Vec<u16> = exe.as_os_str().encode_wide().collect();
    wide.push(0);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        let code = unsafe { GetLastError().0 };
        if code == ERROR_CANCELLED {
            Err("cancelled".to_string())
        } else {
            Err(format!("Windows could not open the administrator prompt (error {code})."))
        }
    }
}
