//! The end of a session: the user signs out, or the computer is switched off.
//!
//! Windows tells the console of a process, but not if the process uses windows
//! or keys, and both processes of the service do. So each has a window that
//! nobody ever sees. Without that the watchdog was ended in the middle of its
//! work, and three starts of the computer looked like three crashes.

use std::io::{Error, Result};
use std::ptr::{null, null_mut};
use std::sync::mpsc::sync_channel;
use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, MSG,
    WM_ENDSESSION, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

use super::wide;

static END: OnceLock<fn()> = OnceLock::new();

/// `end` is called when the session ends; Windows ends this process a moment
/// after it returns.
///
/// # Errors
///
/// When there is no thread or window for it.
pub fn watch(end: fn()) -> Result<()> {
    if END.set(end).is_err() {
        return Err(Error::other("the end is watched already"));
    }
    let (ready, is_ready) = sync_channel(1);
    let thread = std::thread::Builder::new().name("ending".into());
    thread.spawn(move || {
        // SAFETY: a window of this thread and its plain message loop.
        unsafe {
            let made = window();
            let goes_on = made.is_ok();
            let _ = ready.send(made);
            let mut message: MSG = std::mem::zeroed();
            while goes_on && GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    })?;
    let answer = is_ready.recv_timeout(Duration::from_secs(5));
    answer.map_err(Error::other)?
}

/// # Safety
///
/// Only for the thread that handles its messages.
unsafe fn window() -> Result<()> {
    let name = wide("keyrx-ending");
    let (left, top, width, height) = (0, 0, 0, 0);
    // SAFETY: the structures and texts live until the calls return.
    unsafe {
        let module = GetModuleHandleW(null());
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(on_message);
        class.hInstance = module;
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&class);
        // Not one "for messages only": those are not told of the end.
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            left,
            top,
            width,
            height,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if window.is_null() {
            return Err(super::why());
        }
    }
    Ok(())
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    what: WPARAM,
    more: LPARAM,
) -> LRESULT {
    if (message, what != 0) == (WM_ENDSESSION, true) {
        if let Some(end) = END.get() {
            end();
        }
    }
    // SAFETY: hands on exactly what was received.
    unsafe { DefWindowProcW(window, message, what, more) }
}
