//! Read-only PC readiness check: reads a few Windows registry values and the
//! active power plan. Nothing is written or changed. Missing values come back
//! as `None`, and the screen says "Not set" or "Not read" for them.

use noraway_core::readiness::ReadinessInput;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
};
use windows::core::PCWSTR;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_dword(root: HKEY, subkey: &str, value: &str) -> Option<u32> {
    let sub = wide(subkey);
    let val = wide(value);
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            PCWSTR(sub.as_ptr()),
            PCWSTR(val.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if status.0 == 0 && size as usize == std::mem::size_of::<u32>() {
        Some(data)
    } else {
        None
    }
}

/// Read the readiness values. Read-only: no registry key or setting changes.
pub fn read_input() -> ReadinessInput {
    // Game Mode: HKCU\Software\Microsoft\GameBar\AutoGameModeEnabled (1 = on).
    let game_mode =
        read_dword(HKEY_CURRENT_USER, r"Software\Microsoft\GameBar", "AutoGameModeEnabled").map(|v| v != 0);
    // Hardware-accelerated GPU scheduling: HwSchMode 2 = on, 1 = off.
    let hw_gpu_scheduling =
        read_dword(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode")
            .map(|v| v == 2);
    // Core isolation / Memory Integrity.
    let memory_integrity = read_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity",
        "Enabled",
    )
    .map(|v| v != 0);
    // Virtualization-based security.
    let vbs = read_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard",
        "EnableVirtualizationBasedSecurity",
    )
    .map(|v| v != 0);

    ReadinessInput {
        supported: true,
        power_plan: super::optimize::active_power_plan(),
        game_mode,
        hw_gpu_scheduling,
        memory_integrity,
        vbs,
    }
}
