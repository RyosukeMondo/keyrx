//! The board that watchdog and worker share: memory without a name, so only a
//! process that was given the handle can see it.

use std::io::{Error, Result};
use std::ptr::null;

use windows_sys::Win32::Foundation::{
    SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::{CreateEventW, OpenProcess, PROCESS_SYNCHRONIZE};

use super::{why, Handle};
use crate::board::Board;

/// How the worker is told what it was given.
const GIVEN: &str = "KEYRX_GIVEN";

/// What both processes of the service have.
pub struct Shared {
    pub board: &'static Board,
    memory: Handle,
    /// Set when the worker has to end in order.
    pub stop: Handle,
    /// Of the watchdog. Only the worker has it.
    pub watchdog: Option<Handle>,
}

/// Whether children of this process get the handle.
///
/// # Errors
///
/// When Windows refuses.
pub fn hand_down(handle: HANDLE, on: bool) -> Result<()> {
    let flag = if on { HANDLE_FLAG_INHERIT } else { 0 };
    // SAFETY: changes a mark of a handle of this process.
    let done = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, flag) };
    (done != 0).then_some(()).ok_or_else(why)
}

fn board(memory: &Handle) -> Result<&'static Board> {
    // SAFETY: the memory is as large as a board and never unmapped. Windows
    // fills it with zeros, a valid board, and all of it is atomic.
    let board = unsafe {
        let size = size_of::<Board>();
        let view = MapViewOfFile(memory.raw(), FILE_MAP_ALL_ACCESS, 0, 0, size);
        view.Value.cast::<Board>().as_ref()
    };
    board.ok_or_else(why)
}

impl Shared {
    /// For the watchdog.
    ///
    /// # Errors
    ///
    /// When Windows gives no memory.
    pub fn make() -> Result<Self> {
        let size = u32::try_from(size_of::<Board>()).unwrap_or(u32::MAX);
        // SAFETY: plain calls without names; every handle is closed once.
        let (memory, stop) = unsafe {
            let file = INVALID_HANDLE_VALUE;
            let memory = CreateFileMappingW(file, null(), PAGE_READWRITE, 0, size, null());
            let memory = Handle::new(memory)?;
            (memory, Handle::new(CreateEventW(null(), 1, 0, null()))?)
        };
        for handle in [&memory, &stop] {
            hand_down(handle.raw(), true)?;
        }
        Ok(Self {
            board: board(&memory)?,
            memory,
            stop,
            watchdog: None,
        })
    }

    /// The variable for the worker.
    #[must_use]
    pub fn given(&self) -> (&'static str, String) {
        let numbers = [self.memory.raw(), self.stop.raw()].map(|h| h as usize);
        let [memory, stop] = numbers;
        (GIVEN, format!("{memory},{stop},{}", std::process::id()))
    }

    /// For the worker.
    ///
    /// # Errors
    ///
    /// When it was not started by a watchdog.
    pub fn take() -> Result<Self> {
        let given = std::env::var(GIVEN).unwrap_or_default();
        let numbers: Vec<usize> = given.split(',').filter_map(|n| n.parse().ok()).collect();
        let [memory, stop, watchdog] = numbers[..] else {
            return Err(Error::other("the worker is started by `keyrx run` only"));
        };
        let handle = |number: usize| Handle::new(std::ptr::with_exposed_provenance_mut(number));
        let (memory, stop) = (handle(memory)?, handle(stop)?);
        // Processes that read profiles need none of them.
        for handle in [&memory, &stop] {
            hand_down(handle.raw(), false)?;
        }
        let watchdog = u32::try_from(watchdog).unwrap_or(0);
        // SAFETY: gives a handle or null.
        let watchdog = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, watchdog) };
        Ok(Self {
            board: board(&memory)?,
            memory,
            stop,
            watchdog: Some(Handle::new(watchdog)?),
        })
    }
}
