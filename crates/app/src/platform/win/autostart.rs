//! "Start with Windows" for Noraway.
//!
//! This only touches Noraway's own value in the current user's Run key:
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value name `Noraway`.
//! No other registry value is read or changed.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows::core::PCWSTR;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "Noraway";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Turn "Start with Windows" on or off. When on, the Run value holds the
/// quoted full path of this Noraway exe.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    // Read the exe path before opening the key, so an error cannot leave a
    // registry handle open.
    let command = if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("Could not find the Noraway program ({e})."))?;
        Some(format!("\"{}\"", exe.display()))
    } else {
        None
    };

    unsafe {
        let subkey = wide(RUN_KEY);
        let mut hkey = HKEY::default();
        let open = RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), None, KEY_SET_VALUE, &mut hkey);
        if open != ERROR_SUCCESS {
            return Err(format!("Windows could not open the start-up registry key (error {}).", open.0));
        }
        let name = wide(VALUE_NAME);
        let result = if let Some(command) = command {
            let data: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * std::mem::size_of::<u16>());
            RegSetValueExW(hkey, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes))
        } else {
            let removed = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
            // Already absent is the state we want.
            if removed == ERROR_FILE_NOT_FOUND { ERROR_SUCCESS } else { removed }
        };
        let _ = RegCloseKey(hkey);
        if result == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("Windows could not change Start with Windows (error {}).", result.0))
        }
    }
}

/// True when the Run value `Noraway` exists for the current user.
pub fn is_enabled() -> bool {
    unsafe {
        let subkey = wide(RUN_KEY);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), None, KEY_QUERY_VALUE, &mut hkey) != ERROR_SUCCESS {
            return false;
        }
        let name = wide(VALUE_NAME);
        let mut size = 0u32;
        let status = RegQueryValueExW(hkey, PCWSTR(name.as_ptr()), None, None, None, Some(&mut size));
        let _ = RegCloseKey(hkey);
        status == ERROR_SUCCESS
    }
}
