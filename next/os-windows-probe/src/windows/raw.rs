//! Raw Input for all keyboards, also while another window has the focus.

use std::ptr::null_mut;
use std::sync::mpsc::Sender;

use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
    RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_DEVICENAME, RID_INPUT, RIM_TYPEKEYBOARD,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, MSG, WM_INPUT,
};

use super::{Clock, Named};
use crate::pair::Raw;
use crate::stroke::{Bus, Device, Stroke};

const BREAK: u16 = 1;
const E0: u16 = 2;
const E1: u16 = 4;
const DESKTOP_PAGE: u16 = 1;
const KEYBOARD: u16 = 6;
const LONGEST_NAME: usize = 1024;

/// Keyboards by the handle Windows gives them. After unplugging and plugging
/// in again a keyboard has a new handle and so a new number.
#[derive(Default)]
struct Devices(Vec<(usize, Device, Bus)>);

impl Devices {
    fn number(&mut self, handle: HANDLE) -> Option<Device> {
        let key = handle as usize;
        if key == 0 {
            return None;
        }
        if let Some((_, device, _)) = self.0.iter().find(|(h, ..)| *h == key) {
            return Some(*device);
        }
        let device = Device(u16::try_from(self.0.len() + 1).unwrap_or(u16::MAX));
        self.0.push((key, device, Bus::of(&name(handle))));
        Some(device)
    }
}

/// Runs until `WM_QUIT`; gives back what was seen and from which keyboards.
pub fn listen(
    clock: Clock,
    named: Option<Sender<Named>>,
    ready: &dyn Fn(Result<(), String>),
) -> (Vec<Raw>, Vec<(Device, Bus)>) {
    let mut devices = Devices::default();
    let mut seen = Vec::with_capacity(16_384);
    let window = match open() {
        Ok(window) => window,
        Err(why) => {
            ready(Err(why));
            return (seen, Vec::new());
        }
    };
    ready(Ok(()));
    // SAFETY: a plain message loop on the thread that made the window, which
    // is destroyed after the last message.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            let at = clock.now();
            if message.message == WM_INPUT {
                if let Some((stroke, handle)) = read(message.lParam) {
                    let device = devices.number(handle);
                    seen.push(Raw { at, stroke, device });
                    if let (Some(named), Some(device)) = (&named, device) {
                        let _ = named.send((at, stroke, device));
                    }
                }
            }
            // Lets Windows free the message.
            DispatchMessageW(&message);
        }
        DestroyWindow(window);
    }
    let devices = devices.0.into_iter().map(|(_, d, bus)| (d, bus)).collect();
    (seen, devices)
}

fn open() -> Result<HWND, String> {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // SAFETY: the class exists in every Windows, the window is never shown, and
    // the registration structure lives until the call returns.
    unsafe {
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        if window.is_null() {
            return Err(format!("no window: {}", std::io::Error::last_os_error()));
        }
        let keyboards = RAWINPUTDEVICE {
            usUsagePage: DESKTOP_PAGE,
            usUsage: KEYBOARD,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: window,
        };
        if RegisterRawInputDevices(&keyboards, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0 {
            let why = std::io::Error::last_os_error();
            DestroyWindow(window);
            return Err(format!("Windows refused Raw Input: {why}"));
        }
        Ok(window)
    }
}

fn read(lparam: LPARAM) -> Option<(Stroke, HANDLE)> {
    // SAFETY: `input` is as large as said and any bytes are valid in it; the
    // keyboard part is read only if Windows says it is one.
    unsafe {
        let mut input: RAWINPUT = std::mem::zeroed();
        let mut size = size_of::<RAWINPUT>() as u32;
        let got = GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            (&raw mut input).cast(),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        if got == u32::MAX || got == 0 || input.header.dwType != RIM_TYPEKEYBOARD {
            return None;
        }
        let key = input.data.keyboard;
        let has = |flag| key.Flags & flag != 0;
        let stroke = Stroke::from_raw(key.MakeCode, has(E0), has(E1), !has(BREAK))?;
        Some((stroke, input.header.hDevice))
    }
}

/// The name holds maker and serial number; only the bus is kept of it.
fn name(handle: HANDLE) -> String {
    let mut buffer = [0u16; LONGEST_NAME];
    let mut size = LONGEST_NAME as u32;
    // SAFETY: the buffer has the length that is passed.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            handle,
            RIDI_DEVICENAME,
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let length = usize::try_from(got).unwrap_or(0);
    let name = buffer.get(..length).unwrap_or_default();
    String::from_utf16_lossy(name)
}
