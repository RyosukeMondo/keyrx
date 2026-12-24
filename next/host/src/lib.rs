//! The keyrx service without an operating system.
//!
//! [`Service`] is the loop: it takes keyboards, gives what they say to the
//! engine and sends what the engine answers. Everything it needs from a system
//! is the small trait [`Os`]; each `keyrx-os-*` crate implements it and builds
//! the program `keyrx` from it with `cli::main`.
//!
//! Whatever goes wrong, the user must get the plain keyboard back. The six
//! layers that see to it are listed in `docs/rebuild/21-linux-host.md`.
#![forbid(unsafe_code)]

pub mod load;
pub mod os;
pub mod protocol;

pub use os::Os;
