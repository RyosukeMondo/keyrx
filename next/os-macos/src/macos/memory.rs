//! The board that watchdog and worker share: memory without a name, so only a
//! process that was given it can see it.

use std::ffi::CString;
use std::io::{Error, Result};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::board::Board;

/// How the worker is told what it was given.
const GIVEN: &str = "KEYRX_GIVEN";

pub struct Shared {
    pub board: &'static Board,
    memory: OwnedFd,
}

fn done(result: i32) -> Result<i32> {
    if result < 0 {
        return Err(Error::last_os_error());
    }
    Ok(result)
}

fn board(memory: &OwnedFd) -> Result<&'static Board> {
    // SAFETY: the memory is as large as a board and never unmapped. It begins
    // with zeros, a valid board, and all of it is atomic.
    unsafe {
        let how = libc::PROT_READ | libc::PROT_WRITE;
        let (size, fd) = (size_of::<Board>(), memory.as_raw_fd());
        let at = libc::mmap(std::ptr::null_mut(), size, how, libc::MAP_SHARED, fd, 0);
        if at == libc::MAP_FAILED {
            return Err(Error::last_os_error());
        }
        at.cast::<Board>().as_ref().ok_or_else(Error::last_os_error)
    }
}

fn keep_from_children(fd: RawFd, on: bool) -> Result<()> {
    let flag = if on { libc::FD_CLOEXEC } else { 0 };
    // SAFETY: changes a mark of a descriptor.
    done(unsafe { libc::fcntl(fd, libc::F_SETFD, flag) }).map(drop)
}

impl Shared {
    /// For the watchdog.
    ///
    /// # Errors
    ///
    /// When macOS gives no memory.
    pub fn make() -> Result<Self> {
        let name = CString::new(format!("/keyrx.{}", std::process::id()))?;
        let how = libc::O_RDWR | libc::O_CREAT | libc::O_EXCL;
        // SAFETY: the name ends with zero; the descriptor gets one owner. The
        // name is taken away at once, whether somebody else had it or not.
        let memory = unsafe {
            libc::shm_unlink(name.as_ptr());
            let memory = done(libc::shm_open(name.as_ptr(), how, 0o600))?;
            libc::shm_unlink(name.as_ptr());
            OwnedFd::from_raw_fd(memory)
        };
        let size = libc::off_t::try_from(size_of::<Board>()).map_err(Error::other)?;
        // SAFETY: memory of this process.
        done(unsafe { libc::ftruncate(memory.as_raw_fd(), size) })?;
        keep_from_children(memory.as_raw_fd(), true)?;
        Ok(Self {
            board: board(&memory)?,
            memory,
        })
    }

    /// Gives it to this child only.
    pub fn give(&self, worker: &mut Command) {
        let memory = self.memory.as_raw_fd();
        worker.env(GIVEN, memory.to_string());
        // SAFETY: only `fcntl` runs between fork and exec, which is allowed.
        unsafe { worker.pre_exec(move || keep_from_children(memory, false)) };
    }

    /// For the worker.
    ///
    /// # Errors
    ///
    /// When it was not started by a watchdog.
    pub fn take() -> Result<Self> {
        let given = std::env::var(GIVEN).ok().and_then(|n| n.parse().ok());
        let given =
            given.ok_or_else(|| Error::other("the worker is started by `keyrx run` only"))?;
        // Also says whether there is such a descriptor. Processes that read
        // profiles do not get it.
        keep_from_children(given, true)?;
        // SAFETY: it was given to this process, and this is called once.
        let memory = unsafe { OwnedFd::from_raw_fd(given) };
        Ok(Self {
            board: board(&memory)?,
            memory,
        })
    }
}
