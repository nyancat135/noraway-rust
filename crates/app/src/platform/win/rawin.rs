//! Raw Input monitor: a hidden message-only window receives `WM_INPUT` for
//! every mouse and keyboard on the system (even when another app has focus),
//! counts real hardware events per 100 ms window, and reports honest rates,
//! average gaps and peaks.

use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use noraway_core::device_tests::PollingProbe;
use noraway_core::clock::{Clock, RealClock};
use noraway_core::types::{DeviceKind, InputDevice, RateStat};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICE, RAW_INPUT_DATA_COMMAND_FLAGS,
    RAW_INPUT_DEVICE_INFO_COMMAND, RIDEV_INPUTSINK, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostThreadMessageW, RegisterClassW, SetTimer,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW, WM_QUIT, MSG,
};
use windows::core::{PCWSTR, s, w};

use super::FILTER_MS;
use crate::runtime::{Command, InputEvent, InputSource, Shared};

const RID_INPUT: u32 = 0x1000_0003;
const RIDI_DEVICENAME: u32 = 0x2000_0007;
const RIDI_DEVICEINFO: u32 = 0x2000_000b;
const RIM_TYPEMOUSE: u32 = 0;
const RIM_TYPEKEYBOARD: u32 = 1;
const RIM_TYPEHID: u32 = 2;
const WM_INPUT: u32 = 0x00FF;
const WM_TIMER: u32 = 0x0113;

static RESET: AtomicBool = AtomicBool::new(false);
static RESET_POLL: AtomicBool = AtomicBool::new(false);
/// Thread id of the Raw Input monitor, 0 when it is not running.
static MONITOR_TID: AtomicU32 = AtomicU32::new(0);

/// Ask the Raw Input monitor thread to leave its message loop and stop.
/// Called when the app shuts down.
pub fn stop() {
    let tid = MONITOR_TID.swap(0, Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

/// Ask the monitor thread to clear all counters on its next tick.
pub fn reset_stats() {
    RESET.store(true, Ordering::SeqCst);
}

/// Ask the monitor thread to clear the mouse polling-rate probe.
pub fn reset_polling() {
    RESET_POLL.store(true, Ordering::SeqCst);
}

// ---------- raw layouts (kept local so the layout is fixed and clear) ----------

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RawListEntry {
    h_device: isize,
    dw_type: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawHeader {
    dw_type: u32,
    dw_size: u32,
    h_device: isize,
    w_param: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawMouse {
    us_flags: u16,
    button_flags: u16,
    button_data: u16,
    _pad: u16,
    raw_buttons: u32,
    last_x: i32,
    last_y: i32,
    extra_info: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawKeyboard {
    make_code: u16,
    flags: u16,
    reserved: u16,
    vkey: u16,
    message: u32,
    extra_info: u32,
}

// ---------- statistics ----------

#[derive(Default)]
struct Counter {
    windows: [u32; 10],
    idx: usize,
    win_start: f64,
    started: bool,
    peak: u32,
    total: u64,
    last_event_ms: Option<f64>,
    gap_prev_ms: Option<f64>,
    gap_sum_ms: f64,
    gap_n: u64,
    filter_last_ms: Option<f64>,
    pending_peak: u32,
}

impl Counter {
    /// Count one hardware event. `filtered` events go through the input filter window.
    fn note(&mut self, now: f64, filtered: bool) {
        if filtered {
            let filter = FILTER_MS.load(Ordering::SeqCst) as f64;
            if filter > 0.0 {
                if let Some(last) = self.filter_last_ms {
                    if now - last < filter {
                        return;
                    }
                }
            }
            self.filter_last_ms = Some(now);
        }
        if !self.started {
            self.started = true;
            self.win_start = now;
        }
        if let Some(prev) = self.gap_prev_ms {
            let gap = now - prev;
            if gap >= 0.0 && gap <= 500.0 {
                self.gap_sum_ms += gap;
                self.gap_n += 1;
                self.gap_prev_ms = Some(now);
            }
        } else {
            self.gap_prev_ms = Some(now);
        }
        self.windows[self.idx] = self.windows[self.idx].saturating_add(1);
        self.total += 1;
        self.pending_peak = self.pending_peak.saturating_add(1);
        self.last_event_ms = Some(now);
    }

    /// Close finished 100 ms windows and publish the current rate.
    fn tick(&mut self, now: f64) -> RateStat {
        if !self.started {
            return RateStat::default();
        }
        while now - self.win_start >= 100.0 {
            self.peak = self.peak.max(self.windows[self.idx]);
            self.windows[self.idx] = 0;
            self.idx = (self.idx + 1) % 10;
            self.win_start += 100.0;
        }
        let rate: u32 = self.windows.iter().sum();
        RateStat {
            rate: rate as f32,
            avg_gap_ms: if self.gap_n > 0 { Some(self.gap_sum_ms / self.gap_n as f64) } else { None },
            peak: self.peak.max(rate),
            total: self.total,
            last_event_at: self.last_event_ms,
        }
    }

    fn clear(&mut self) {
        *self = Counter::default();
    }
}

struct RawState {
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Command>,
    clock: RealClock,
    mouse: Counter,
    keyboard: Counter,
    poll: PollingProbe,
    devices: Vec<InputDevice>,
    mouse_active: Option<usize>,
    keyboard_active: Option<usize>,
    ticks: u64,
}

static STATE: OnceLock<Mutex<Option<RawState>>> = OnceLock::new();

fn with_state(f: impl FnOnce(&mut RawState)) {
    if let Some(lock) = STATE.get() {
        if let Ok(mut guard) = lock.lock() {
            if let Some(st) = guard.as_mut() {
                f(st);
            }
        }
    }
}

// ---------- window procedure ----------

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_INPUT => {
            let _ = wparam;
            unsafe { handle_raw_input(lparam) };
            LRESULT(0)
        }
        WM_TIMER => {
            with_state(on_timer);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn handle_raw_input(lparam: LPARAM) {
    let mut buf = [0u64; 32];
    let mut size: u32 = (size_of::<u64>() * buf.len()) as u32;
    let got = unsafe {
        GetRawInputData(
            windows::Win32::UI::Input::HRAWINPUT(lparam.0 as *mut core::ffi::c_void),
            RAW_INPUT_DATA_COMMAND_FLAGS(RID_INPUT),
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            &mut size,
            size_of::<RawHeader>() as u32,
        )
    };
    if got == u32::MAX || got == 0 {
        return;
    }
    let total = got as usize;
    if total < size_of::<RawHeader>() || total > size_of::<u64>() * buf.len() {
        return;
    }
    // Read the copied report as bytes. `buf` holds u64 words, so pointer
    // arithmetic on it steps 8 bytes at a time; the payload starts right
    // after the header in bytes (24 on x64), not 24 words in.
    let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, total) };
    let header = unsafe { *(bytes.as_ptr() as *const RawHeader) };
    let payload = &bytes[size_of::<RawHeader>()..];
    let h = header.h_device;

    match header.dw_type {
        0 /* RIM_TYPEMOUSE */ => {
            if payload.len() < size_of::<RawMouse>() {
                return;
            }
            let mouse = unsafe { *(payload.as_ptr() as *const RawMouse) };
            if h == 0 {
                return;
            }
            let buttons = mouse.button_flags;
            let mut events: Vec<InputEvent> = Vec::new();
            let mut pressed = false;
            let pair = |flag: u16, name: &str, events: &mut Vec<InputEvent>, pressed: &mut bool| {
                if buttons & flag != 0 {
                    events.push(InputEvent::Mouse { name: name.to_string(), down: true });
                    *pressed = true;
                }
                if buttons & (flag << 1) != 0 {
                    events.push(InputEvent::Mouse { name: name.to_string(), down: false });
                }
            };
            pair(0x0001, "left", &mut events, &mut pressed);
            pair(0x0004, "right", &mut events, &mut pressed);
            pair(0x0010, "middle", &mut events, &mut pressed);
            pair(0x0040, "x1", &mut events, &mut pressed);
            pair(0x0100, "x2", &mut events, &mut pressed);
            let _ = mouse.button_data;
            let moved = mouse.last_x != 0 || mouse.last_y != 0;
            if !moved && !pressed && events.is_empty() {
                return; // no useful change (for example a horizontal wheel tilt)
            }
            with_state(|st| {
                let now = st.clock.now_ms();
                st.mouse.note(now, pressed);
                // Every real mouse report feeds the polling-rate check.
                st.poll.note(now);
                if let Some(pos) = st.devices.iter().position(|d| d.kind == DeviceKind::Mouse) {
                    st.mouse_active = Some(pos);
                    for (i, d) in st.devices.iter_mut().enumerate() {
                        if d.kind == DeviceKind::Mouse {
                            d.active = i == pos;
                        }
                    }
                }
                let _ = h;
                for ev in events {
                    let _ = st.tx.send(Command::Input(ev));
                }
            });
        }
        1 /* RIM_TYPEKEYBOARD */ => {
            if payload.len() < size_of::<RawKeyboard>() {
                return;
            }
            let kb = unsafe { *(payload.as_ptr() as *const RawKeyboard) };
            if h == 0 {
                return;
            }
            if kb.vkey == 0 {
                return;
            }
            let down = kb.flags & 0x0001 == 0;
            let vk = kb.vkey as u32;
            with_state(|st| {
                let now = st.clock.now_ms();
                st.keyboard.note(now, false);
                if let Some(pos) = st.devices.iter().position(|d| d.kind == DeviceKind::Keyboard) {
                    st.keyboard_active = Some(pos);
                    for (i, d) in st.devices.iter_mut().enumerate() {
                        if d.kind == DeviceKind::Keyboard {
                            d.active = i == pos;
                        }
                    }
                }
                let _ = st.tx.send(Command::Input(InputEvent::Key { vk, down }));
            });
        }
        _ => {}
    }
}

fn on_timer(st: &mut RawState) {
    if RESET.swap(false, Ordering::SeqCst) {
        st.mouse.clear();
        st.keyboard.clear();
    }
    if RESET_POLL.swap(false, Ordering::SeqCst) {
        st.poll.reset();
    }
    let now = st.clock.now_ms();
    let mouse = st.mouse.tick(now);
    let keyboard = st.keyboard.tick(now);
    // How long ago the last mouse report arrived (None = none since start).
    let mouse_idle_ms = mouse.last_event_at.map(|t| (now - t).max(0.0));
    let polling_hz = st.poll.measured_hz();
    let polling_samples = st.poll.samples();
    let devices = st.devices.clone();
    st.ticks += 1;
    if st.ticks % 50 == 0 {
        // Re-scan the device list every 5 seconds so hot-plugged gear shows up.
        let fresh = enumerate_devices();
        if !fresh.is_empty() {
            let active_names: Vec<String> = st
                .devices
                .iter()
                .filter(|d| d.active)
                .map(|d| d.name.clone())
                .collect();
            st.devices = fresh
                .into_iter()
                .map(|mut d| {
                    d.active = active_names.contains(&d.name);
                    d
                })
                .collect();
        }
    }
    if let Ok(mut s) = st.shared.lock() {
        s.monitor.source = InputSource::RawInput;
        s.monitor.mouse = mouse;
        s.monitor.keyboard = keyboard;
        s.monitor.mouse_idle_ms = mouse_idle_ms;
        s.monitor.devices = devices;
        s.monitor.helper_connected = true;
        s.monitor.helper_version = Some("Rust Raw Input".to_string());
        s.monitor.helper_error = None;
        s.monitor.mouse_polling_hz = polling_hz;
        s.monitor.mouse_polling_samples = polling_samples;
    }
}

// ---------- thread start ----------

pub fn spawn(shared: Arc<Mutex<Shared>>, tx: Sender<Command>) {
    let _ = STATE.set(Mutex::new(None));
    let _ = thread::Builder::new().name("noraway-rawinput".to_string()).spawn(move || run(shared, tx));
}

fn run(shared: Arc<Mutex<Shared>>, tx: Sender<Command>) {
    MONITOR_TID.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    let devices = enumerate_devices();
    {
        let mut guard = STATE.get_or_init(|| Mutex::new(None)).lock().unwrap();
        *guard = Some(RawState {
            shared: shared.clone(),
            tx,
            clock: RealClock::new(),
            mouse: Counter::default(),
            keyboard: Counter::default(),
            poll: PollingProbe::default(),
            devices,
            mouse_active: None,
            keyboard_active: None,
            ticks: 0,
        });
    }

    unsafe {
        let hinstance = match GetModuleHandleW(None) {
            Ok(h) => h,
            Err(_) => {
                fail(shared, "GetModuleHandleW failed".to_string());
                return;
            }
        };
        let class_name = w!("NorawayRawInputSink");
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
            WINDOW_EX_STYLE(0),
            class_name,
            w!("NorawayRawInputSink"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE_HANDLE),
            None,
            Some(hinstance.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                fail(shared, format!("Raw Input window could not be created: {e}"));
                return;
            }
        };
        let devs = [
            RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd },
            RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x06, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd },
        ];
        if let Err(e) = RegisterRawInputDevices(&devs, size_of::<RAWINPUTDEVICE>() as u32) {
            fail(shared, format!("Raw Input devices could not be registered: {e}"));
            return;
        }
        SetTimer(Some(hwnd), 1, 100, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, Some(hwnd), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    MONITOR_TID.store(0, Ordering::SeqCst);
}

fn fail(shared: Arc<Mutex<Shared>>, message: String) {
    if let Ok(mut s) = shared.lock() {
        s.monitor.source = InputSource::None;
        s.monitor.helper_connected = false;
        s.monitor.helper_version = None;
        s.monitor.helper_error = Some(message);
    }
}

// `HWND_MESSAGE` is `-3` as a handle value.
const HWND_MESSAGE_HANDLE: HWND = HWND(-3isize as *mut core::ffi::c_void);

// ---------- devices and friendly names ----------

#[derive(Clone, Copy, Default)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// GUID_DEVCLASS_HIDCLASS {745a17a0-74d3-11d0-b6fe-00a0c90f57da}
const GUID_DEVCLASS_HIDCLASS: Guid = Guid {
    data1: 0x745a17a0,
    data2: 0x74d3,
    data3: 0x11d0,
    data4: [0xb6, 0xfe, 0x00, 0xa0, 0xc9, 0x0f, 0x57, 0xda],
};

#[repr(C)]
struct SpDevInfoData {
    cb_size: u32,
    class_guid: [u8; 16],
    dev_inst: u32,
    reserved: usize,
}

type FnSetupDiGetClassDevsW = unsafe extern "system" fn(*const Guid, *const u16, isize, u32) -> isize;
type FnSetupDiEnumDeviceInfo = unsafe extern "system" fn(isize, u32, *mut SpDevInfoData) -> i32;
type FnSetupDiGetDeviceInstanceIdW =
    unsafe extern "system" fn(isize, *const SpDevInfoData, *mut u16, u32, *mut u32) -> i32;
type FnSetupDiDestroyDeviceInfoList = unsafe extern "system" fn(isize) -> i32;
type FnCmLocateDevNodeW = unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32;
type FnCmGetDevNodeRegistryPropertyW =
    unsafe extern "system" fn(u32, u32, *mut u32, *mut core::ffi::c_void, *mut u32, u32) -> u32;
type FnCmGetParent = unsafe extern "system" fn(*mut u32, u32, u32) -> u32;

struct SetupApi {
    get_class_devs: FnSetupDiGetClassDevsW,
    enum_device_info: FnSetupDiEnumDeviceInfo,
    get_instance_id: FnSetupDiGetDeviceInstanceIdW,
    destroy_list: FnSetupDiDestroyDeviceInfoList,
    cm_locate: FnCmLocateDevNodeW,
    cm_get_property: FnCmGetDevNodeRegistryPropertyW,
    cm_get_parent: FnCmGetParent,
}

unsafe impl Send for SetupApi {}
unsafe impl Sync for SetupApi {}

fn load_proc<T: Copy>(module: isize, name: windows::core::PCSTR) -> Option<T> {
    unsafe {
        let proc = GetProcAddress(windows::Win32::Foundation::HMODULE(module as *mut core::ffi::c_void), name)?;
        let f: T = std::mem::transmute_copy(&proc);
        Some(f)
    }
}

fn setup_api() -> Option<&'static SetupApi> {
    static API: OnceLock<Option<SetupApi>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let setupapi = windows::Win32::System::LibraryLoader::LoadLibraryW(w!("setupapi.dll")).ok()?;
        let cfgmgr = windows::Win32::System::LibraryLoader::LoadLibraryW(w!("cfgmgr32.dll")).ok()?;
        let a = setupapi.0 as isize;
        let c = cfgmgr.0 as isize;
        Some(SetupApi {
            get_class_devs: load_proc(a, s!("SetupDiGetClassDevsW"))?,
            enum_device_info: load_proc(a, s!("SetupDiEnumDeviceInfo"))?,
            get_instance_id: load_proc(a, s!("SetupDiGetDeviceInstanceIdW"))?,
            destroy_list: load_proc(a, s!("SetupDiDestroyDeviceInfoList"))?,
            cm_locate: load_proc(c, s!("CM_Locate_DevNodeW"))?,
            cm_get_property: load_proc(c, s!("CM_Get_DevNode_Registry_PropertyW"))?,
            cm_get_parent: load_proc(c, s!("CM_Get_Parent"))?,
        })
    })
    .as_ref()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Find the HID instance id that matches a Raw Input device path.
fn hid_instance_for_path(api: &SetupApi, path: &str) -> Option<Vec<u16>> {
    let cleaned = path.strip_prefix(r"\\?\").unwrap_or(path);
    let mut parts = cleaned.split('#');
    let (a, b) = (parts.next()?, parts.next()?);
    let wanted = format!("{}#{}", a, b).to_lowercase();
    unsafe {
        // DIGCF_PRESENT (0x2) | DIGCF_DEVICEINTERFACE not needed; we list HID nodes.
        let set = (api.get_class_devs)(&GUID_DEVCLASS_HIDCLASS, std::ptr::null(), 0, 0x2);
        if set == 0 || set == -1 {
            return None;
        }
        let mut found = None;
        let mut index = 0u32;
        let mut buf = [0u16; 512];
        loop {
            let mut did = SpDevInfoData {
                cb_size: size_of::<SpDevInfoData>() as u32,
                class_guid: [0; 16],
                dev_inst: 0,
                reserved: 0,
            };
            if (api.enum_device_info)(set, index, &mut did) == 0 {
                break;
            }
            index += 1;
            let mut len = 0u32;
            if (api.get_instance_id)(set, &did, buf.as_mut_ptr(), buf.len() as u32, &mut len) != 0 {
                let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let id = String::from_utf16_lossy(&buf[..n]);
                let mut id_parts = id.split('\\');
                if let (Some(x), Some(y)) = (id_parts.next(), id_parts.next()) {
                    if format!("{}#{}", x, y).to_lowercase() == wanted {
                        found = Some(buf[..=n].to_vec());
                        break;
                    }
                }
            }
        }
        (api.destroy_list)(set);
        found
    }
}

fn read_property(api: &SetupApi, node: u32, property: u32) -> Option<String> {
    let mut reg_type = 0u32;
    let mut buf = [0u16; 256];
    let mut size = (buf.len() * 2) as u32;
    let cr = unsafe {
        (api.cm_get_property)(
            node,
            property,
            &mut reg_type,
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut size,
            0,
        )
    };
    if cr != 0 || size == 0 {
        return None;
    }
    // REG_SZ (1) or REG_MULTI_SZ (7) come back as UTF-16 text.
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..n]).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

fn generic_input_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with("hid-compliant")
        || lower.starts_with("usb input device")
        || lower.starts_with("usb composite device")
        || lower.contains("usb 输入设备")
        || lower.contains("hid 键盘")
        || lower.contains("hid-compliant")
        || lower == "hid keyboard device"
        || lower == "hid mouse device"
}

/// Walk the device tree up until a real product name appears.
fn friendly_name_for_hid(path: &str) -> Option<String> {
    let api = setup_api()?;
    let instance = hid_instance_for_path(api, path)?;
    unsafe {
        let mut node = 0u32;
        if (api.cm_locate)(&mut node, instance.as_ptr(), 0) != 0 {
            return None;
        }
        for _ in 0..8 {
            // CM_DRP_FRIENDLYNAME = 0x0C, CM_DRP_DEVICEDESC = 0x00
            let friendly = read_property(api, node, 0x0C);
            let desc = read_property(api, node, 0x00);
            for candidate in [friendly, desc].into_iter().flatten() {
                if !generic_input_name(&candidate) {
                    return Some(candidate);
                }
            }
            let mut parent = 0u32;
            if (api.cm_get_parent)(&mut parent, node, 0) != 0 {
                break;
            }
            node = parent;
        }
    }
    None
}

/// Last resort: make a readable name from the HID path.
fn name_from_path(path: &str) -> (String, Option<String>) {
    let upper = path.to_uppercase();
    let vid = upper
        .find("VID_")
        .and_then(|i| upper.get(i + 4..i + 8))
        .map(|s| format!("VID {s}"));
    let pid = upper
        .find("PID_")
        .and_then(|i| upper.get(i + 4..i + 8))
        .map(|s| format!("PID {s}"));
    let ids = match (vid, pid) {
        (Some(v), Some(p)) => format!(" ({v}, {p})"),
        (Some(v), None) => format!(" ({v})"),
        (None, Some(p)) => format!(" ({p})"),
        _ => String::new(),
    };
    (format!("HID device{ids}"), None)
}

fn enumerate_devices() -> Vec<InputDevice> {
    let mut devices = Vec::new();
    unsafe {
        let mut count = 0u32;
        let first = GetRawInputDeviceList(None, &mut count, size_of::<RawListEntry>() as u32);
        if first == u32::MAX || count == 0 {
            return devices;
        }
        let mut list = vec![RawListEntry::default(); count as usize];
        let got = GetRawInputDeviceList(
            Some(list.as_mut_ptr() as *mut _),
            &mut count,
            size_of::<RawListEntry>() as u32,
        );
        if got == u32::MAX {
            return devices;
        }
        let mut seen: Vec<String> = Vec::new();
        for entry in list.iter().take(count as usize) {
            if entry.h_device == 0 {
                continue;
            }
            // Device info for the class (and HID usage for HID nodes).
            let mut info = [0u32; 10];
            info[0] = (info.len() * 4) as u32;
            let mut info_size = (info.len() * 4) as u32;
            let info_ok = GetRawInputDeviceInfoW(
                Some(windows::Win32::Foundation::HANDLE(entry.h_device as *mut core::ffi::c_void)),
                RAW_INPUT_DEVICE_INFO_COMMAND(RIDI_DEVICEINFO),
                Some(info.as_mut_ptr() as *mut core::ffi::c_void),
                &mut info_size,
            );
            let mut kind = match entry.dw_type {
                RIM_TYPEMOUSE => DeviceKind::Mouse,
                RIM_TYPEKEYBOARD => DeviceKind::Keyboard,
                _ => DeviceKind::Other,
            };
            if entry.dw_type == RIM_TYPEHID && info_ok != u32::MAX {
                // RID_DEVICE_INFO_HID: usUsagePage / usUsage live in the 6th word.
                let usage_word = info[5];
                let page = (usage_word & 0xFFFF) as u16;
                let usage = (usage_word >> 16) as u16;
                if page == 0x01 && usage == 0x02 {
                    kind = DeviceKind::Mouse;
                } else if page == 0x01 && usage == 0x06 {
                    kind = DeviceKind::Keyboard;
                } else if page == 0x01 && usage == 0x05 {
                    kind = DeviceKind::Other;
                } else {
                    continue; // consumer controls, vendor collections and other noise
                }
            }
            if kind == DeviceKind::Other {
                continue;
            }
            // Device name from its HID path.
            let mut chars = 0u32;
            let h = windows::Win32::Foundation::HANDLE(entry.h_device as *mut core::ffi::c_void);
            GetRawInputDeviceInfoW(Some(h), RAW_INPUT_DEVICE_INFO_COMMAND(RIDI_DEVICENAME), None, &mut chars);
            if chars == 0 || chars == u32::MAX {
                continue;
            }
            let mut name_buf = vec![0u16; chars as usize + 1];
            let mut name_size = (name_buf.len() * 2) as u32;
            let ok = GetRawInputDeviceInfoW(
                Some(h),
                RAW_INPUT_DEVICE_INFO_COMMAND(RIDI_DEVICENAME),
                Some(name_buf.as_mut_ptr() as *mut core::ffi::c_void),
                &mut name_size,
            );
            if ok == u32::MAX {
                continue;
            }
            let n = name_buf.iter().position(|&c| c == 0).unwrap_or(name_buf.len());
            let path = String::from_utf16_lossy(&name_buf[..n]);
            if path.is_empty() {
                continue;
            }
            let (name, _) = match friendly_name_for_hid(&path) {
                Some(friendly) => (friendly, None),
                None => name_from_path(&path),
            };
            // One row per physical name: Raw Input lists every collection (mouse + keyboard
            // interface + consumer control) of the same device separately.
            let key = format!("{}|{}", kind.label(), name.to_lowercase());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            devices.push(InputDevice {
                index: devices.len(),
                kind,
                name,
                active: false,
            });
        }
    }
    // Mice first, then keyboards, each sorted by name, like the Electron helper.
    devices.sort_by(|a, b| {
        let ka = (a.kind != DeviceKind::Mouse, a.name.to_lowercase());
        let kb = (b.kind != DeviceKind::Mouse, b.name.to_lowercase());
        ka.cmp(&kb)
    });
    for (i, d) in devices.iter_mut().enumerate() {
        d.index = i;
    }
    devices
}
