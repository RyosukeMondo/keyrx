//! Enumerating keyboards requires no registration. A registration lives only
//! inside a dedicated foreground window, for one row and one chosen handle.
use keyrx_os_windows::{keys::Raw, windows::wide};
use serde_json::{json, Value};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Devices::HumanInterfaceDevice::{HidD_GetManufacturerString, HidD_GetProductString},
    Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM},
    Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
    UI::{Input::*, WindowsAndMessaging::*},
};

fn model(path: &[u16]) -> String {
    // SAFETY: terminated device path obtained from Windows; zero access,
    // no reports read or written. Strings are bounded by the stack buffers.
    unsafe {
        let file = CreateFileW(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        );
        if file == INVALID_HANDLE_VALUE {
            return String::new();
        }
        let mut make = [0u16; 128];
        let mut product = [0u16; 128];
        HidD_GetManufacturerString(file, make.as_mut_ptr().cast(), 256);
        HidD_GetProductString(file, product.as_mut_ptr().cast(), 256);
        CloseHandle(file);
        let text = |s: &[u16]| {
            String::from_utf16_lossy(s)
                .split('\0')
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        format!("{} {}", text(&make), text(&product))
            .trim()
            .to_owned()
    }
}

fn describe(handle: HANDLE) -> Option<Value> {
    // GetRawInputDeviceInfoW requires DWORD alignment even for WCHARs.
    #[repr(align(4))]
    struct Aligned([u16; 1025]);
    let mut buf = Aligned([0; 1025]);
    let path = &mut buf.0;
    let mut count = 1024;
    // SAFETY: capacity in WCHARs, with an extra zero for CreateFile.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            handle,
            RIDI_DEVICENAME,
            path.as_mut_ptr().cast(),
            &mut count,
        )
    };
    let name = String::from_utf16_lossy(path.get(..got as usize)?);
    let name = name.trim_end_matches('\0').to_ascii_uppercase();
    if name.is_empty() {
        return None;
    }
    let hid = name.starts_with(r"\\?\HID#");
    let product = if hid { model(path) } else { String::new() };
    let mut token = DefaultHasher::new();
    (&name, &product).hash(&mut token);
    let label = if product.is_empty() {
        "キーボード"
    } else {
        &product
    };
    let bus = name
        .split('#')
        .nth(1)
        .unwrap_or_default()
        .split('&')
        .filter(|s| s.starts_with("VID_") || s.starts_with("PID_"))
        .collect::<Vec<_>>()
        .join(" ");
    Some(
        json!({"id":format!("{:016x}",token.finish()),"label":format!("{label} {bus}").trim(),"handle":(handle as usize).to_string()}),
    )
}

pub(crate) fn devices() -> Value {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 128;
    let mut all = [RAWINPUTDEVICELIST {
        hDevice: null_mut(),
        dwType: 0,
    }; 128];
    // SAFETY: at most 128 entries. Fail closed if the list changed or is larger.
    let got = unsafe { GetRawInputDeviceList(all.as_mut_ptr(), &mut count, size) };
    let list = all.get(..got as usize).unwrap_or_default();
    Value::Array(
        list.iter()
            .filter(|d| d.dwType == RIM_TYPEKEYBOARD && !d.hDevice.is_null())
            .filter_map(|d| describe(d.hDevice))
            .collect(),
    )
}

fn selected(message: LPARAM, handle: usize) -> Option<&'static str> {
    // SAFETY: queried only for a WM_INPUT on this thread. Inspect the header
    // first, so other devices' key payloads are never requested.
    unsafe {
        let mut header: RAWINPUTHEADER = std::mem::zeroed();
        let h = size_of::<RAWINPUTHEADER>() as u32;
        let mut n = h;
        let raw = message as HRAWINPUT;
        if GetRawInputData(raw, RID_HEADER, (&raw mut header).cast(), &mut n, h) != h
            || header.dwType != RIM_TYPEKEYBOARD
            || header.hDevice as usize != handle
        {
            return None;
        }
        let mut input: RAWINPUT = std::mem::zeroed();
        let mut n = size_of::<RAWINPUT>() as u32;
        let got = GetRawInputData(raw, RID_INPUT, (&raw mut input).cast(), &mut n, h);
        if got == u32::MAX
            || got <= h
            || input.header.hDevice != header.hDevice
            || input.header.dwType != RIM_TYPEKEYBOARD
        {
            return None;
        }
        let k = input.data.keyboard;
        let key = Raw::told(k.MakeCode, k.Flags, k.VKey, 0, 0)?;
        if !key.down {
            return None;
        }
        key.place().key()?.name()
    }
}

static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn collect(handle: String, alive: impl Fn() -> bool) -> Option<Vec<String>> {
    let _only = BUSY.try_lock().ok()?;
    let target = handle.parse().ok()?;
    if !alive() {
        return None;
    }
    // SAFETY: standard class with a dedicated thread and message queue.
    // Do not register until the operator clicks this exact window.
    unsafe {
        let window=CreateWindowExW(WS_EX_TOPMOST|WS_EX_TOOLWINDOW,wide("STATIC").as_ptr(),
            wide("\r\nkeyrx   配列の登録\r\n\r\nここをクリックして左から順に押します。\r\nもう一度クリックで確定。右クリックで中止。").as_ptr(),
            WS_VISIBLE|WS_POPUP|WS_BORDER|0x101,120,120,560,166,null_mut(),null_mut(),null_mut(),null());
        if window.is_null() {
            return None;
        }
        let result = row(window, target, alive);
        let remove = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_REMOVE,
            hwndTarget: null_mut(),
        };
        RegisterRawInputDevices(&remove, 1, size_of::<RAWINPUTDEVICE>() as u32);
        DestroyWindow(window);
        result
    }
}

fn row(window: HWND, handle: usize, alive: impl Fn() -> bool) -> Option<Vec<String>> {
    let mut keys = Vec::new();
    let mut armed = false;
    let device = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 6,
        dwFlags: RIDEV_DEVNOTIFY,
        hwndTarget: window,
    };
    // SAFETY: window is owned by this thread through the call. No INPUTSINK,
    // text translation, hook, timing or history. Only unique positions survive.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while alive() {
            if armed && GetForegroundWindow() != window {
                return None;
            }
            if PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) == 0 {
                std::thread::sleep(Duration::from_millis(8));
                continue;
            }
            match message.message {
                WM_CLOSE | WM_RBUTTONDOWN | WM_QUIT => return None,
                WM_INPUT_DEVICE_CHANGE if armed && message.wParam == 2 => return None,
                WM_LBUTTONDOWN if message.hwnd == window && GetForegroundWindow() == window => {
                    if armed {
                        return Some(keys);
                    }
                    if RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0
                    {
                        return None;
                    }
                    armed = true;
                    SetWindowTextW(window,wide("\r\n登録中   キーを左から順に押してください。\r\n\r\nクリックで確定   右クリックで中止").as_ptr());
                }
                WM_INPUT if armed && message.hwnd == window && GetForegroundWindow() == window => {
                    if let Some(key) = selected(message.lParam, handle) {
                        if keys.len() < 40 && !keys.iter().any(|k| k == key) {
                            keys.push(key.to_owned());
                            SetWindowTextW(window,wide(&format!("\r\n登録中   {} 個   最後のキー  {}\r\n\r\nクリックで確定   右クリックで中止",keys.len(),key)).as_ptr());
                        }
                    }
                }
                _ => {}
            }
            DispatchMessageW(&message);
        }
    }
    None
}
