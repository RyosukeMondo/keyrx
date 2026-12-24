//! Ends its process if it lives too long or a thread hangs. Each process has
//! one. It needs nothing from the other threads: no message, no lock.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, SetThreadPriority, TerminateProcess, WaitForSingleObject,
    THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};

use super::now;
use crate::board::Board;
use crate::guide::HARD_LIMIT;
use crate::Micros;

/// Codes a process ends with, for the trials and for the record.
pub const FAILED: u32 = 10;
const TOO_LONG: u32 = 11;
const WINDOW_HANGS: u32 = 12;
const HOOK_HANGS: u32 = 13;
const RAW_HANGS: u32 = 14;
const WAY_OUT: u32 = 15;
const WINDOW_IS_GONE: u32 = 16;
const NOT_ENDING: u32 = 17;

const LOOK_EVERY: Duration = Duration::from_millis(100);
/// The measuring process gives its own end this long.
const TIME_TO_END: Micros = 1_000_000;
/// Longer than the window may hang before its own guard ends it.
const NO_WINDOW: Micros = 7_000_000;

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
        self.sign.store(now().max(1), Ordering::Release);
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
        if sign != 0 && now().saturating_sub(sign) > self.patience {
            end_at_once(self.code);
        }
    }
}

pub static WINDOW: Watched = Watched::new(5_000_000, WINDOW_HANGS);
pub static HOOK: Watched = Watched::new(2_000_000, HOOK_HANGS);
pub static RAW: Watched = Watched::new(2_000_000, RAW_HANGS);

/// What the measuring process looks at besides its own threads.
pub struct OtherSide {
    pub board: &'static Board,
    /// Handle of the process with the window.
    pub process: isize,
    /// The process with the window may live no longer than this.
    pub limit: Micros,
}

/// # Errors
/// If Windows gives no thread. Then nothing may be measured.
pub fn start(other: Option<OtherSide>) -> std::io::Result<()> {
    let guard = std::thread::Builder::new().spawn(move || {
        // SAFETY: a plain call about this thread.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        let mut beat = (0, now());
        let mut asked_to_end = None;
        loop {
            std::thread::sleep(LOOK_EVERY);
            if now() >= HARD_LIMIT {
                end_at_once(TOO_LONG);
            }
            for watched in [&WINDOW, &HOOK, &RAW] {
                watched.look();
            }
            if let Some(other) = &other {
                other.look(&mut beat, &mut asked_to_end);
            }
        }
    })?;
    drop(guard);
    Ok(())
}

impl OtherSide {
    fn look(&self, beat: &mut (u32, Micros), asked_to_end: &mut Option<Micros>) {
        self.board.lives();
        // The way out needs nobody else: this ends the hook at once.
        if self.board.way_out() {
            end_at_once(WAY_OUT);
        }
        if now() >= self.limit {
            end_at_once(TOO_LONG);
        }
        let window_beat = self.board.window_beat();
        if window_beat != beat.0 {
            *beat = (window_beat, now());
        }
        // SAFETY: asks about a handle this process was given.
        let lives = unsafe { WaitForSingleObject(self.process as _, 0) } == WAIT_TIMEOUT;
        if !lives || now() - beat.1 > NO_WINDOW {
            end_at_once(WINDOW_IS_GONE);
        }
        if self.board.is_over() && now() - *asked_to_end.get_or_insert(now()) > TIME_TO_END {
            end_at_once(NOT_ENDING);
        }
    }
}

/// Not `exit`: that waits for other threads and could hang with them. Windows
/// takes hook, window and threads away with the process.
pub fn end_at_once(code: u32) {
    // SAFETY: ends this very process.
    unsafe { TerminateProcess(GetCurrentProcess(), code) };
}
