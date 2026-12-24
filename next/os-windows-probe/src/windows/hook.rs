//! The low-level keyboard hook. It hands every key on; it cannot stop one.

use std::cell::RefCell;
use std::ptr::null_mut;
use std::sync::atomic::Ordering;
use std::sync::{MutexGuard, TryLockError};

use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT,
    LLKHF_EXTENDED, LLKHF_INJECTED, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use super::thread::{looping, messages, Looping};
use super::{fault, guard, SHARED};
use crate::brake::{Brake, LONGEST_WAIT};
use crate::code::{Stroke, WayOut};
use crate::record::{Record, Ticket};
use crate::Micros;

/// The hook gives up counting a key rather than wait longer for the counts.
const PATIENCE: Micros = 1_000;

#[derive(Default)]
struct Side {
    way_out: WayOut,
    brake: Brake,
}

thread_local! {
    static SIDE: RefCell<Side> = RefCell::default();
}

/// Starts the hook on its own thread; it is gone when `end` returns.
pub fn start() -> Result<Looping, String> {
    looping(&guard::HOOK, |ready| {
        // SAFETY: `on_key` has the signature Windows asks for and stays
        // loaded; the hook is removed before this thread ends.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
            if hook.is_null() {
                let why = GetLastError();
                ready(Err(format!(
                    "Windowsがキーを見ることを許しませんでした(番号 {why})。\n何も変わっていません。"
                )));
                return;
            }
            ready(Ok(()));
            messages(&guard::HOOK, |_| {});
            UnhookWindowsHookEx(hook);
        }
    })
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, info: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION Windows passes a pointer to this structure.
        let key = unsafe { &*(info as *const KBDLLHOOKSTRUCT) };
        if key.flags & LLKHF_INJECTED == 0 {
            look(key, message);
        }
    }
    // SAFETY: hands on exactly what was received.
    unsafe { CallNextHookEx(null_mut(), code, message, info) }
}

fn look(key: &KBDLLHOOKSTRUCT, message: WPARAM) {
    let down = matches!(u32::try_from(message), Ok(WM_KEYDOWN | WM_SYSKEYDOWN));
    let extended = key.flags & LLKHF_EXTENDED != 0;
    let Some(stroke) = Stroke::from_hook(key.scanCode, extended, down) else {
        return;
    };
    // SAFETY: only asks for a number.
    let late = unsafe { GetTickCount() }.wrapping_sub(key.time);
    SIDE.with(|side| {
        // Taken already means Windows called again from within: let it pass.
        if let Ok(mut side) = side.try_borrow_mut() {
            side.stroke(stroke, late);
        }
    });
}

impl Side {
    fn stroke(&mut self, stroke: Stroke, late: u32) {
        if self.way_out.sees(stroke) {
            SHARED.way_out.store(true, Ordering::Release);
        } else if let Some(step) = SHARED.step().filter(|_| SHARED.in_front()) {
            fault::at("hook");
            self.hold(step, stroke, late);
        }
    }

    /// Holds the key back until Raw Input names its keyboard.
    fn hold(&mut self, step: usize, stroke: Stroke, late: u32) {
        if !self.brake.may_wait(late) {
            if let Some(mut record) = counts() {
                record.not_held(step);
            }
            return;
        }
        let start = SHARED.now();
        let Some((ticket, false)) = count(step, stroke) else {
            return;
        };
        // Gives way instead of sleeping: a sleep on Windows takes far longer
        // than what is measured here.
        while SHARED.met.load(Ordering::Acquire) < ticket && SHARED.now() - start < LONGEST_WAIT {
            std::thread::yield_now();
        }
        self.brake.waited(SHARED.now() - start);
    }
}

fn count(step: usize, stroke: Stroke) -> Option<(Ticket, bool)> {
    let at = SHARED.now();
    Some(counts()?.hook(at, step, stroke))
}

/// The counts, unless another thread keeps them too long.
fn counts() -> Option<MutexGuard<'static, Record>> {
    let start = SHARED.now();
    loop {
        match SHARED.record.try_lock() {
            Ok(record) => return Some(record),
            Err(TryLockError::Poisoned(record)) => return Some(record.into_inner()),
            Err(TryLockError::WouldBlock) if SHARED.now() - start < PATIENCE => {
                std::thread::yield_now();
            }
            Err(TryLockError::WouldBlock) => return None,
        }
    }
}
