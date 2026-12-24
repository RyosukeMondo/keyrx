//! Raw Input for all keyboards, on a thread and a hidden window of its own, as
//! a remapper in the background would have it.

use std::ptr::null_mut;
use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::{GetLastError, HANDLE, HWND, LPARAM};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
    RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_DEVICENAME, RID_INPUT, RIM_TYPEKEYBOARD,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, WM_INPUT,
};

use super::thread::{looping, messages, Looping};
use super::{fault, guard, wide, SHARED};
use crate::code::Stroke;
use crate::record::Bus;

const BREAK: u16 = 1;
const E0: u16 = 2;
const E1: u16 = 4;
const DESKTOP_PAGE: u16 = 1;
const KEYBOARD: u16 = 6;
const LONGEST_NAME: usize = 1024;

/// Keyboards by the handle Windows gives them. After unplugging and plugging
/// in again a keyboard has a new handle and so a new number.
#[derive(Default)]
struct Keyboards(Vec<usize>);

impl Keyboards {
    /// `None` if Windows names no keyboard: then a program sent the key.
    fn number(&mut self, handle: HANDLE) -> Option<usize> {
        let key = handle as usize;
        if key == 0 {
            return None;
        }
        let known = self.0.iter().position(|h| *h == key);
        Some(known.unwrap_or_else(|| {
            self.0.push(key);
            let bus = Bus::of(&name(handle));
            SHARED.record().keyboards.push(bus);
            self.0.len() - 1
        }))
    }
}

/// Starts listening on its own thread; it is over when `end` returns.
pub fn start() -> Result<Looping, String> {
    looping(&guard::RAW, |ready| {
        let window = match open() {
            Ok(window) => window,
            Err(why) => return ready(Err(why)),
        };
        ready(Ok(()));
        let mut keyboards = Keyboards::default();
        messages(&guard::RAW, |message| {
            if message.message == WM_INPUT && SHARED.in_front() {
                stroke(message.lParam, &mut keyboards);
            }
            // SAFETY: hands on what was received, so Windows frees the message.
            unsafe { DispatchMessageW(message) };
        });
        // SAFETY: made by this thread; Raw Input ends with it.
        unsafe { DestroyWindow(window) };
    })
}

fn stroke(message: LPARAM, keyboards: &mut Keyboards) {
    let at = SHARED.now();
    fault::at("raw");
    let Some((stroke, handle)) = read(message) else {
        return;
    };
    let Some(keyboard) = keyboards.number(handle) else {
        return;
    };
    let met = SHARED.record().raw(at, stroke, keyboard);
    if let Some(ticket) = met {
        SHARED.met.fetch_max(ticket, Ordering::AcqRel);
    }
}

fn open() -> Result<HWND, String> {
    let class = wide("STATIC");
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
            return Err(refused(GetLastError()));
        }
        let all = RAWINPUTDEVICE {
            usUsagePage: DESKTOP_PAGE,
            usUsage: KEYBOARD,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: window,
        };
        if RegisterRawInputDevices(&all, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0 {
            let why = GetLastError();
            DestroyWindow(window);
            return Err(refused(why));
        }
        Ok(window)
    }
}

fn refused(why: u32) -> String {
    format!(
        "Windowsがキーボードの番号を教えてくれませんでした(番号 {why})。\n何も変わっていません。"
    )
}

fn read(message: LPARAM) -> Option<(Stroke, HANDLE)> {
    // SAFETY: `input` is as large as said and any bytes are valid in it; the
    // keyboard part is read only if Windows says it is one.
    unsafe {
        let mut input: RAWINPUT = std::mem::zeroed();
        let mut size = size_of::<RAWINPUT>() as u32;
        let got = GetRawInputData(
            message as HRAWINPUT,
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
