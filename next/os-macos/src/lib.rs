//! keyrx on macOS without a driver: an event tap in, posted events out. What it
//! does and what it cannot do: `docs/rebuild/31-macos-host.md`.
//!
//! Everything that decides something is free of macOS and tested anywhere; the
//! calls are in `macos`, behind the trait [`machine::Machine`].
#![deny(unsafe_code)]

pub mod beat;
pub mod board;
pub mod borrow;
pub mod events;
pub mod fake;
pub mod front;
pub mod gate;
pub mod keys;
pub mod machine;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod macos;
pub mod names;
pub mod os;
pub mod output;
pub mod remappers;
pub mod roster;
pub mod sight;
