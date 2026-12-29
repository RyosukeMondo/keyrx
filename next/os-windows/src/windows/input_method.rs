//! Whether the input method of the window in front is on. Only this is asked,
//! never what it composes.

use std::ptr::null_mut;

use keyrx_host::in_front::InputMethod;
use windows_sys::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, SendMessageTimeoutW,
    GUITHREADINFO, SMTO_ABORTIFHUNG,
};

use super::look::layout_in_front_is_japanese;

/// `WM_IME_CONTROL`, and what it asks for. The input method of every window
/// answers it, also in programs that use the newer way to talk to it.
const CONTROL: u32 = 0x283;
const IS_IT_OPEN: usize = 5;
/// A program that does not answer in this time is taken as before.
const PATIENCE_MS: u32 = 50;

/// `None`: no window is there, or its program does not answer.
pub fn in_front() -> Option<InputMethod> {
    let japanese = layout_in_front_is_japanese() == Some(true);
    let language = if japanese { "ja" } else { "" }.to_owned();
    // SAFETY: the structure says its size; the rest only asks for numbers.
    let on = unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return None;
        }
        let mut thread: GUITHREADINFO = std::mem::zeroed();
        thread.cbSize = size_of::<GUITHREADINFO>() as u32;
        let id = GetWindowThreadProcessId(window, null_mut());
        // The part of the window that gets the keys can have one of its own.
        let has_focus = GetGUIThreadInfo(id, &mut thread) != 0 && !thread.hwndFocus.is_null();
        let input = ImmGetDefaultIMEWnd(if has_focus { thread.hwndFocus } else { window });
        if input.is_null() {
            0
        } else {
            let (how, mut answer) = (SMTO_ABORTIFHUNG, 0);
            let (ask, limit) = (IS_IT_OPEN, PATIENCE_MS);
            let done = SendMessageTimeoutW(input, CONTROL, ask, 0, how, limit, &mut answer);
            if done == 0 {
                return None;
            }
            answer
        }
    };
    let on = on != 0;
    Some(InputMethod { on, language })
}
