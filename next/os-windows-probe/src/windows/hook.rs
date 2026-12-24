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
    LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_LOWER_IL_INJECTED, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use super::measure::SHARED;
use super::thread::{looping, messages, Looping};
use super::{fault, guard, now};
use crate::board::Board;
use crate::brake::{Brake, LONGEST_WAIT};
use crate::code::{Stroke, WayOut};
use crate::counts::Cell;
use crate::guide::STEPS;
use crate::record::Record;
use crate::Micros;

/// The hook counts a key as "busy" rather than wait longer for the strokes.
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
///
/// # Errors
/// The number Windows gave as the reason.
pub fn start() -> Result<Looping, u32> {
    looping(&guard::HOOK, |ready| {
        // SAFETY: `on_key` has the signature Windows asks for and stays
        // loaded; the hook is removed before this thread ends.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
            if hook.is_null() {
                return ready(Err(GetLastError()));
            }
            ready(Ok(()));
            messages(&guard::HOOK, |_| {});
            UnhookWindowsHookEx(hook);
        }
    })
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, info: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && !fault::hook_is_silent() {
        // SAFETY: for HC_ACTION Windows passes a pointer to this structure.
        look(unsafe { &*(info as *const KBDLLHOOKSTRUCT) }, message);
    }
    // SAFETY: hands on exactly what was received.
    unsafe { CallNextHookEx(null_mut(), code, message, info) }
}

fn look(key: &KBDLLHOOKSTRUCT, message: WPARAM) {
    let Some(board) = SHARED.board() else {
        return;
    };
    let down = matches!(u32::try_from(message), Ok(WM_KEYDOWN | WM_SYSKEYDOWN));
    let extended = key.flags & LLKHF_EXTENDED != 0;
    let injected = key.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED) != 0;
    let stroke = Stroke::from_hook(key.scanCode, extended, down);
    // SAFETY: only asks for a number.
    let late = unsafe { GetTickCount() }.wrapping_sub(key.time);
    let phase = SHARED.phase();
    let count = |cell| {
        if let Some(phase) = phase {
            board.count(phase, cell);
        }
    };
    count(Cell::Called);
    if injected {
        count(Cell::Injected);
    }
    let Some(stroke) = stroke else {
        if !injected {
            count(Cell::Unusable);
        }
        return;
    };
    SIDE.with(|side| {
        // Taken already means Windows called again from within: let it pass.
        let Ok(mut side) = side.try_borrow_mut() else {
            return count(Cell::Busy);
        };
        // A remapper may send the way out again: that counts too.
        if side.way_out.sees(stroke) {
            board.take_way_out();
        } else if let Some(phase) = phase.filter(|_| !injected) {
            fault::at("hook");
            side.stroke(board, phase, stroke, late);
        }
    });
}

impl Side {
    /// In the measurement, holds the key back until Raw Input names its
    /// keyboard. The check only looks.
    fn stroke(&mut self, board: &Board, phase: usize, stroke: Stroke, late: u32) {
        let holds = phase >= STEPS;
        if holds && !self.brake.may_wait(late) {
            return board.count(phase, Cell::NotHeld);
        }
        let start = now();
        let Some(mut record) = record() else {
            return board.count(phase, Cell::Busy);
        };
        let (ticket, known) = record.hook(board, now(), phase, stroke);
        drop(record);
        if !holds || known {
            return;
        }
        // Gives way instead of sleeping: a sleep on Windows takes far longer
        // than what is measured here.
        while SHARED.met.load(Ordering::Acquire) < ticket && now() - start < LONGEST_WAIT {
            std::thread::yield_now();
        }
        self.brake.waited(now() - start);
    }
}

/// The strokes, unless another thread keeps them too long.
fn record() -> Option<MutexGuard<'static, Record>> {
    let start = now();
    loop {
        match SHARED.record.try_lock() {
            Ok(record) => return Some(record),
            Err(TryLockError::Poisoned(record)) => return Some(record.into_inner()),
            Err(TryLockError::WouldBlock) if now() - start < PATIENCE => {
                std::thread::yield_now();
            }
            Err(TryLockError::WouldBlock) => return None,
        }
    }
}
