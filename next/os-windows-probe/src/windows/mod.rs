//! The part that talks to Windows: the window, one thread for the hook, one
//! for Raw Input, and a guard that ends the program if one of them hangs.
//! How each kind of end is handled: `docs/rebuild/24-windows-keyboards.md`.

mod fault;
mod guard;
mod hook;
mod paint;
mod raw;
mod thread;
mod window;

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, MessageBoxW, MB_ICONINFORMATION,
};

use crate::record::Record;
use crate::Micros;

/// What the threads share. No key is in it, except for the moment `Record`
/// needs to find the other view of a stroke.
struct Shared {
    start: Instant,
    /// The window of the program, 0 before it exists.
    window: AtomicIsize,
    /// The step whose keys are counted, from 1; 0 is none.
    step: AtomicUsize,
    /// The newest ticket Raw Input named the keyboard of.
    met: AtomicU64,
    /// Both Ctrl and Esc were pressed.
    way_out: AtomicBool,
    record: Mutex<Record>,
}

static SHARED: LazyLock<Shared> = LazyLock::new(|| Shared {
    start: Instant::now(),
    window: AtomicIsize::new(0),
    step: AtomicUsize::new(0),
    met: AtomicU64::new(0),
    way_out: AtomicBool::new(false),
    record: Mutex::default(),
});

impl Shared {
    fn now(&self) -> Micros {
        u64::try_from(self.start.elapsed().as_micros()).unwrap_or(u64::MAX)
    }

    fn record(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn step(&self) -> Option<usize> {
        self.step.load(Ordering::Acquire).checked_sub(1)
    }

    /// Whether keys go to the window of this program.
    fn in_front(&self) -> bool {
        // SAFETY: only asks for a number.
        let front: HWND = unsafe { GetForegroundWindow() };
        !front.is_null() && front as isize == self.window.load(Ordering::Relaxed)
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Shows the window and returns when it is closed.
pub fn run() {
    // A failed program must not go on half alive. The message is dropped: it
    // is not needed, and nobody has to check what could be in it.
    std::panic::set_hook(Box::new(|_| guard::end_at_once(guard::FAILED)));
    LazyLock::force(&SHARED);
    if !is_only_one() {
        say("この測定はもう動いています。先に開いた窓を使ってください。");
        return;
    }
    if guard::start().is_err() {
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
