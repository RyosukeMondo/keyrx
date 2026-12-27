//! Raw Input: what the programs got although the hook may say otherwise. See
//! `gate/past.rs` for what it is good for.
//!
//! Windows tells it to the window of [`super::eyes`], which nobody sees, and only
//! while the hook is set. It holds keys only in memory and only their last times.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RIDEV_REMOVE, RID_INPUT, RIM_TYPEKEYBOARD,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetMessageTime;

use crate::keys::Raw;

/// The window that is told.
static WINDOW: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());

pub fn window_is(window: HWND) {
    WINDOW.store(window, Ordering::Release);
}

/// Begins to listen, or ends it. Without it keyrx works, but a key that went past
/// a slow hook can stay down until it is pressed once more.
pub fn listen(on: bool) {
    const DESKTOP_PAGE: u16 = 1;
    const KEYBOARD: u16 = 6;
    let window = WINDOW.load(Ordering::Acquire);
    if window.is_null() {
        return;
    }
    let keyboards = RAWINPUTDEVICE {
        usUsagePage: DESKTOP_PAGE,
        usUsage: KEYBOARD,
        dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
        // Windows wants none for the end.
        hwndTarget: if on { window } else { null_mut() },
    };
    // SAFETY: one structure of the size that is said, which lives until the call
    // returns; the window stays as long as the process.
    let done =
        unsafe { RegisterRawInputDevices(&keyboards, 1, size_of::<RAWINPUTDEVICE>() as u32) };
    if done == 0 && on {
        eprintln!("keyrx: Windows gives no Raw Input: {}", super::why());
    }
}

/// What a `WM_INPUT` says; `None`: it is not about a key of a keyboard. To be
/// called by the thread that handles the message.
pub fn read(message: LPARAM) -> Option<Raw> {
    // SAFETY: `input` is as large as said and any bytes are valid in it; the part
    // about keyboards is read only if Windows says that it is one.
    unsafe {
        let mut input: RAWINPUT = std::mem::zeroed();
        let mut size = size_of::<RAWINPUT>() as u32;
        let head = size_of::<RAWINPUTHEADER>() as u32;
        let into = (&raw mut input).cast();
        let got = GetRawInputData(message as HRAWINPUT, RID_INPUT, into, &mut size, head);
        if got == u32::MAX || got == 0 || input.header.dwType != RIM_TYPEKEYBOARD {
            return None;
        }
        // Keys that programs send have no keyboard.
        if input.header.hDevice.is_null() {
            return None;
        }
        let key = input.data.keyboard;
        let time = GetMessageTime().cast_unsigned();
        Raw::told(
            key.MakeCode,
            key.Flags,
            key.VKey,
            key.ExtraInformation,
            time,
        )
    }
}
