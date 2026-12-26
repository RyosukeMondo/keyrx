//! The calls to macOS. Nothing here decides anything that could be decided
//! without macOS.
//!
//! Nothing here ever asks for a permission: macOS would show a window. Where a
//! permission is missing, the call that would need it is not made.

pub mod event;
mod ffi;
pub mod hid;
pub mod look;
mod machine;
mod memory;
mod prepare;
pub mod process;
mod sign_in;
mod tap;

pub use machine::Real;
pub use prepare::prepare;
pub use process::{open, Desktop, THE_MAC};

use std::sync::LazyLock;
use std::time::Instant;

use keyrx_engine::Micros;
use keyrx_host::in_front::Where;
use keyrx_host::os::{Keyboard, OsError};

use crate::roster::Roster;

/// The program `keyrx`.
#[must_use]
pub fn main() -> std::process::ExitCode {
    use keyrx_host::cli;
    cli::main(&cli::System {
        open,
        list: keyboards,
        prepare,
        session: look::watch_session,
        notices: keyrx_host::notice::nowhere,
        in_front: Where::Inside(look::open_eye),
        platform: &THE_MAC,
    })
}

fn keyboards() -> Result<Vec<Keyboard>, OsError> {
    let mut roster = Roster::default();
    roster.change(hid::keyboards(&crate::machine::Codes::Untouched));
    Ok(roster.keyboards())
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Microseconds since this process first asked, and one second. The clock
/// stands still while the computer sleeps.
#[must_use]
pub fn now() -> Micros {
    let passed = u64::try_from(START.elapsed().as_micros()).unwrap_or(u64::MAX);
    passed.saturating_add(1_000_000)
}
