//! The calls to Windows. Nothing here decides anything that could be decided
//! without Windows.

mod drivers;
mod ending;
mod eye;
mod eyes;
pub mod fault;
mod hook;
mod input_method;
pub mod look;
mod machine;
mod memory;
mod past;
pub mod pipe;
mod prepare;
mod process;
pub mod programs;
mod sign_in;
pub mod user;

pub use eyes::{watch as watch_session, watch_keys};
pub use machine::{down, let_go, Real};
pub use prepare::prepare;
pub use process::{open, Pc};

use std::sync::LazyLock;
use std::time::Instant;

use crate::roster::Roster;
use keyrx_engine::Micros;
use keyrx_host::in_front::Where;
use keyrx_host::os::{Keyboard, OsError};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath};

/// The program `keyrx`.
#[must_use]
pub fn main() -> std::process::ExitCode {
    use keyrx_host::cli;
    cli::main(&cli::System {
        open,
        list: keyboards,
        prepare,
        session: watch_session,
        notices: keyrx_host::notice::nowhere,
        in_front: Where::Inside(eye::open),
        platform: &Pc,
    })
}

fn keyboards() -> Result<Vec<Keyboard>, OsError> {
    let mut roster = Roster::default();
    roster.change(drivers::once()?.marked);
    Ok(roster.keyboards())
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Microseconds since this process first asked, and one second: 0 stays free
/// for "never".
#[must_use]
pub fn now() -> Micros {
    let passed = u64::try_from(START.elapsed().as_micros()).unwrap_or(u64::MAX);
    passed.saturating_add(1_000_000)
}

/// Text as Windows wants it, with a zero at the end.
#[must_use]
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// What Windows gave as the reason, in its own words.
#[must_use]
pub fn why() -> std::io::Error {
    std::io::Error::last_os_error()
}

/// The folder for programs that only an administrator can change. Windows is asked,
/// because a variable of the same name can be set by anybody.
///
/// # Errors
///
/// When Windows does not say.
pub fn program_files() -> std::io::Result<std::path::PathBuf> {
    let mut text = std::ptr::null_mut();
    // SAFETY: Windows gives a text with a zero at the end, which is given back.
    unsafe {
        let none = std::ptr::null_mut();
        let error = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, none, &mut text);
        let path = (error == 0).then(|| {
            let length = (0..).take_while(|at| *text.add(*at) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
        });
        CoTaskMemFree(text.cast());
        path.map(Into::into)
            .ok_or_else(|| std::io::Error::from_raw_os_error(error))
    }
}

/// Closes the handle when it goes.
#[derive(Debug)]
pub struct Handle(HANDLE);

// SAFETY: a handle is a number that every thread of the process may use.
unsafe impl Send for Handle {}
// SAFETY: as above.
unsafe impl Sync for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle of this process, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

impl Handle {
    /// # Errors
    ///
    /// Why Windows gave none: null, or the value for "invalid".
    pub fn new(handle: HANDLE) -> std::io::Result<Self> {
        if handle.is_null() || handle as isize == -1 {
            return Err(why());
        }
        Ok(Self(handle))
    }

    #[must_use]
    pub fn raw(&self) -> HANDLE {
        self.0
    }
}

/// The number of the last error.
#[must_use]
pub fn last_error() -> u32 {
    // SAFETY: only asks for a number.
    unsafe { GetLastError() }
}
