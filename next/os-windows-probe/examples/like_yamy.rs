//! For the trial in Wine only: does with keys what yamy does. Its low-level
//! hook stops every key a keyboard sends, and it sends the key again itself.
//! Written from the description of that behaviour. Ends after a minute.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[allow(unsafe_code)]
mod like_yamy {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetTimer,
        SetWindowsHookExW, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLKHF_UP, MSG, WH_KEYBOARD_LL, WM_APP,
        WM_TIMER,
    };

    unsafe extern "system" fn on_key(code: i32, message: WPARAM, info: LPARAM) -> LRESULT {
        // SAFETY: Windows passes this structure when the code is 0.
        unsafe {
            let key = &*(info as *const KBDLLHOOKSTRUCT);
            if code != 0 || key.flags & LLKHF_INJECTED != 0 {
                return CallNextHookEx(null_mut(), code, message, info);
            }
            let up = usize::from(key.flags & LLKHF_UP != 0);
            let this = windows_sys::Win32::System::Threading::GetCurrentThreadId();
            PostThreadMessageW(this, WM_APP, key.scanCode as usize, up as isize);
        }
        1
    }

    pub fn run() {
        // SAFETY: plain calls; every structure lives until its call returns.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
            SetTimer(null_mut(), 1, 60_000, None);
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 && message.message != WM_TIMER {
                if message.message != WM_APP {
                    DispatchMessageW(&message);
                    continue;
                }
                let up = if message.lParam == 0 {
                    0
                } else {
                    KEYEVENTF_KEYUP
                };
                let ki = KEYBDINPUT {
                    wVk: 0,
                    wScan: message.wParam as u16,
                    dwFlags: KEYEVENTF_SCANCODE | up,
                    time: 0,
                    dwExtraInfo: 0,
                };
                let input = INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki },
                };
                SendInput(1, &input, size_of::<INPUT>() as i32);
            }
        }
    }
}

fn main() {
    #[cfg(windows)]
    like_yamy::run();
}
