//! The measuring process: hook and Raw Input, and nobody's window.

use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use windows_sys::Win32::System::Memory::{MapViewOfFile, FILE_MAP_ALL_ACCESS};

use super::{front, guard, hook, now, raw};
use crate::board::{Board, State};
use crate::record::Record;

/// What the threads share. No key is in it, except for the moment `Record`
/// needs to find the other view of a stroke.
pub struct Shared {
    /// The newest ticket Raw Input named the keyboard of.
    pub met: AtomicU64,
    pub record: Mutex<Record>,
    board: AtomicPtr<Board>,
}

pub static SHARED: LazyLock<Shared> = LazyLock::new(|| Shared {
    met: AtomicU64::new(0),
    record: Mutex::default(),
    board: AtomicPtr::default(),
});

impl Shared {
    pub fn record(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `None` only before the start.
    pub fn board(&self) -> Option<&'static Board> {
        // SAFETY: null or the shared memory, which stays until the process ends.
        unsafe { self.board.load(Ordering::Acquire).as_ref() }
    }

    /// What is counted now: only while the window of the other process is in
    /// front.
    pub fn phase(&self) -> Option<usize> {
        let board = self.board()?;
        board.phase().filter(|_| front() == board.window())
    }
}

/// `numbers`: the shared memory, the process with the window, and how many
/// microseconds are left. Windows gave both handles to this process.
pub fn run_as_child(numbers: &[u64]) {
    let &[memory, process, limit] = numbers else {
        return;
    };
    // SAFETY: a wrong handle gives null; the size is asked for.
    let board = unsafe {
        let view = MapViewOfFile(memory as _, FILE_MAP_ALL_ACCESS, 0, 0, size_of::<Board>());
        view.Value.cast::<Board>().as_ref()
    };
    let Some(board) = board else {
        return;
    };
    let other = guard::OtherSide {
        board,
        process: process as isize,
        limit,
    };
    if guard::start(Some(other)).is_ok() {
        run(board);
    }
}

/// Measures until the board says that it is over.
pub fn run(board: &'static Board) {
    SHARED
        .board
        .store(std::ptr::from_ref(board).cast_mut(), Ordering::Release);
    let raw = match raw::start(board) {
        Ok(raw) => raw,
        Err(why) => return board.set_state(State::NoRaw(why)),
    };
    // Last, so that a new hook is the first Windows calls.
    match hook::start() {
        Ok(hook) => {
            board.set_state(State::Ready);
            while !board.is_over() {
                std::thread::sleep(Duration::from_millis(50));
                SHARED.record().forget(board, now());
            }
            hook.end();
        }
        Err(why) => board.set_state(State::NoHook(why)),
    }
    raw.end();
}
