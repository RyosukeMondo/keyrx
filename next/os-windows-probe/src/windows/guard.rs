//! Ends the program if it lives too long or a thread hangs. It needs nothing
//! from the other threads: no message, no lock.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, SetThreadPriority, TerminateProcess,
    THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};

use super::SHARED;
use crate::guide::HARD_LIMIT;
use crate::Micros;

/// Codes the program ends with, for the tests.
pub const FAILED: u32 = 10;
const TOO_LONG: u32 = 11;
const WINDOW_HANGS: u32 = 12;
const HOOK_HANGS: u32 = 13;
const RAW_HANGS: u32 = 14;
const WAY_OUT_HANGS: u32 = 15;

const LOOK_EVERY: Duration = Duration::from_millis(100);

/// A thread that must show that it is alive.
pub struct Watched {
    /// Last sign of life, 0 while there is nothing to watch.
    sign: AtomicU64,
    /// Thread to ask for a sign, 0 for one that gives it unasked.
    thread: AtomicU32,
    patience: Micros,
    code: u32,
}

impl Watched {
    const fn new(patience: Micros, code: u32) -> Self {
        Self {
            sign: AtomicU64::new(0),
            thread: AtomicU32::new(0),
            patience,
            code,
        }
    }

    pub fn alive(&self) {
        self.sign.store(SHARED.now().max(1), Ordering::Release);
    }

    pub fn ask(&self, thread: u32) {
        self.thread.store(thread, Ordering::Release);
    }

    pub fn gone(&self) {
        self.thread.store(0, Ordering::Release);
        self.sign.store(0, Ordering::Release);
    }

    fn look(&self) {
        let thread = self.thread.load(Ordering::Acquire);
        if thread != 0 {
            // SAFETY: only posts a message; a thread that is gone gives an error.
            unsafe { PostThreadMessageW(thread, WM_APP, 0, 0) };
        }
        let sign = self.sign.load(Ordering::Acquire);
        if sign != 0 && SHARED.now().saturating_sub(sign) > self.patience {
            end_at_once(self.code);
        }
    }
}

pub static WINDOW: Watched = Watched::new(5_000_000, WINDOW_HANGS);
pub static HOOK: Watched = Watched::new(2_000_000, HOOK_HANGS);
pub static RAW: Watched = Watched::new(2_000_000, RAW_HANGS);
/// How long the window may take to follow both Ctrl and Esc.
const FOLLOW_WAY_OUT: Micros = 1_000_000;

/// # Errors
/// If Windows gives no thread. Then nothing may be measured.
pub fn start() -> std::io::Result<()> {
    let guard = std::thread::Builder::new().spawn(|| {
        // SAFETY: a plain call about this thread.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        let mut asked_out = None;
        loop {
            std::thread::sleep(LOOK_EVERY);
            let now = SHARED.now();
            if now >= HARD_LIMIT {
                end_at_once(TOO_LONG);
            }
            for watched in [&WINDOW, &HOOK, &RAW] {
                watched.look();
            }
            // The window clears this once the hook is gone.
            if SHARED.way_out.load(Ordering::Acquire) {
                if now - *asked_out.get_or_insert(now) > FOLLOW_WAY_OUT {
                    end_at_once(WAY_OUT_HANGS);
                }
            } else {
                asked_out = None;
            }
        }
    })?;
    drop(guard);
    Ok(())
}

/// Not `exit`: that waits for other threads and could hang with them. Windows
/// takes hook, window and threads away with the process.
pub fn end_at_once(code: u32) {
    // SAFETY: ends this very process.
    unsafe { TerminateProcess(GetCurrentProcess(), code) };
}
