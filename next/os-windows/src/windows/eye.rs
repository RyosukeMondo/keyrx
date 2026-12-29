//! Which program is in front, for rules that ask for one. Only the name of the
//! program file is asked for, never the title of a window. And whether its input
//! method is on.

use std::io::{Error, Result};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use keyrx_host::in_front::{Eye, InputMethod, May, Seen};
use keyrx_host::protocol::Reason;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetForegroundWindow, GetWindowThreadProcessId,
};

use super::look::desktop_is_there;
use super::{input_method, why, wide, Handle};
use crate::program::{is_a_frame, name_of};

/// How often another window came to the front.
static CHANGES: Mutex<u64> = Mutex::new(0);
static CHANGED: Condvar = Condvar::new();

/// Another window may be in front.
pub fn changed() {
    *CHANGES.lock().unwrap_or_else(PoisonError::into_inner) += 1;
    CHANGED.notify_all();
}

/// Windows tells of no change when the user clicks a window that wanted to be
/// in front when its program started and was not let. So it is also asked, more
/// often than anybody types after a click.
const ASK: Duration = Duration::from_millis(100);

struct Desktop {
    /// The changes that were looked at.
    known: Option<u64>,
    /// The number of the window that was in front then.
    window: usize,
    /// What it said last.
    input: Option<InputMethod>,
}

/// # Errors
///
/// Never: every program of the user may ask this.
pub fn open(_may: May) -> std::result::Result<Box<dyn Eye>, Reason> {
    Ok(Box::new(Desktop {
        known: None,
        window: 0,
        input: None,
    }))
}

impl Eye for Desktop {
    fn look(&mut self, within: Duration) -> Result<Seen> {
        let end = Instant::now() + within;
        let mut told = self.is_told(ASK.min(within));
        while !told && self.is_as_before() && Instant::now() < end {
            told = self.is_told(ASK);
        }
        let window = window_in_front() as usize;
        if !told && window != self.window {
            super::eyes::look(&[]);
        }
        self.window = window;
        let seen = in_front();
        // A program that does not answer now has it as before.
        self.input = input_method::in_front().or(self.input.take());
        Ok(seen)
    }

    fn input_method(&mut self) -> Option<InputMethod> {
        self.input.clone()
    }
}

impl Desktop {
    fn is_as_before(&self) -> bool {
        window_in_front() as usize == self.window
            && input_method::in_front().is_none_or(|now| self.input.as_ref() == Some(&now))
    }

    /// Waits until Windows tells of a change, at most this long.
    fn is_told(&mut self, within: Duration) -> bool {
        let changes = CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
        let nothing_new = |changes: &mut u64| self.known == Some(*changes);
        let waited = CHANGED.wait_timeout_while(changes, within, nothing_new);
        let (changes, _) = waited.unwrap_or_else(PoisonError::into_inner);
        self.known.replace(*changes) != Some(*changes)
    }
}

fn window_in_front() -> HWND {
    // SAFETY: only asks for a number.
    unsafe { GetForegroundWindow() }
}

fn in_front() -> Seen {
    if !desktop_is_there() {
        return Seen::Nothing;
    }
    let window = window_in_front();
    if window.is_null() {
        return Seen::Nothing;
    }
    match program(window).map(|name| (is_a_frame(&name), name)) {
        Ok((false, name)) => Seen::Program(name),
        // A program of the store is inside the window of another one.
        Ok((true, frame)) => Seen::Program(inside(window).unwrap_or(frame)),
        Err(e) => Seen::Unknown(Reason::other(format!(
            "Windows does not say which program is in front: {e}"
        ))),
    }
}

fn inside(frame: HWND) -> Option<String> {
    /// The frame is there first, the program in it a moment later.
    const TRIES: u32 = 20;
    let class = wide("Windows.UI.Core.CoreWindow");
    let (first, any) = (std::ptr::null_mut(), std::ptr::null());
    for _ in 0..TRIES {
        // SAFETY: the text ends with zero and lives until the call returns.
        let window = unsafe { FindWindowExW(frame, first, class.as_ptr(), any) };
        if !window.is_null() {
            return program(window).ok();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

fn program(window: HWND) -> Result<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffer is as large as said; the handle is closed by `Handle`.
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        let process = Handle::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process))?;
        let into = path.as_mut_ptr();
        if QueryFullProcessImageNameW(process.raw(), PROCESS_NAME_WIN32, into, &mut length) == 0 {
            return Err(why());
        }
    }
    let path = String::from_utf16_lossy(path.get(..length as usize).unwrap_or_default());
    name_of(&path).ok_or_else(|| Error::other("the program has no name"))
}
