//! keyrx on Windows without a driver: a low-level keyboard hook in, SendInput
//! out. What it does and what it cannot do: `docs/rebuild/29-windows-host.md`.
//!
//! Everything that decides something is free of Windows and tested anywhere;
//! the calls are in `windows`, behind the trait [`machine::Machine`].
#![deny(unsafe_code)]

pub mod board;
pub mod caps;
pub mod check;
pub mod drivers;
pub mod fake;
pub mod front;
pub mod gate;
pub mod keys;
pub mod life;
pub mod machine;
pub mod marks;
pub mod os;
pub mod output;
pub mod program;
pub mod remappers;
pub mod roster;
pub mod sent;
pub mod sight;
pub mod times;
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod windows;
