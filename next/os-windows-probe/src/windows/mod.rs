//! The part that talks to Windows. One program, two processes:
//!
//! - the one a person starts has the window (`window`) and never touches keys;
//! - it starts itself again (`child`) as the measuring process (`measure`),
//!   which has hook and Raw Input and no window anybody can see.
//!
//! They must be apart: Windows does not call a low-level keyboard hook while
//! the window in front belongs to a process that registered Raw Input for
//! keyboards. How each kind of end is handled is in
//! `docs/rebuild/24-windows-keyboards.md`.

mod child;
mod fault;
mod guard;
mod hook;
mod measure;
mod paint;
mod processes;
mod raw;
mod thread;
mod window;

use std::sync::LazyLock;
use std::time::Instant;

use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, MessageBoxW, MB_ICONINFORMATION,
};

use crate::Micros;

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Time since the start of this process.
fn now() -> Micros {
    u64::try_from(START.elapsed().as_micros()).unwrap_or(u64::MAX)
}

/// The window that gets the keys now, 0 for none.
fn front() -> u64 {
    // SAFETY: only asks for a number.
    unsafe { GetForegroundWindow() as u64 }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Runs as the window or, with the arguments `child` gives, as the measuring
/// process.
pub fn run() {
    // A failed process must not go on half alive. The message is dropped: it
    // is not needed, and nobody has to check what could be in it.
    std::panic::set_hook(Box::new(|_| guard::end_at_once(guard::FAILED)));
    LazyLock::force(&START);
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() == Some(child::MEASURE) {
        let numbers: Vec<u64> = arguments.filter_map(|a| a.parse().ok()).collect();
        return measure::run_as_child(&numbers);
    }
    if !is_only_one() {
        say("この測定はもう動いています。先に開いた窓を使ってください。");
        return;
    }
    if guard::start(None).is_err() {
        say("安全のための見張りを始められないので、測定しません。");
        return;
    }
    if let Err(why) = window::show() {
        say(&why);
    }
}

/// Windows gives the name back when the program ends, however it ends.
fn is_only_one() -> bool {
    let name = wide("Local\\keyrx-os-windows-probe");
    // SAFETY: the name ends with zero; the handle is kept until the end.
    unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn say(text: &str) {
    let (text, title) = (wide(text), wide("キーボードの測定"));
    // SAFETY: both texts end with zero and live until the call returns.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_ICONINFORMATION,
        )
    };
}
