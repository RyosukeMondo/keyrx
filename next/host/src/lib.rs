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

#[cfg(unix)]
pub mod answers;
pub mod beat;
mod board;
pub mod choice;
#[cfg(unix)]
pub mod cli;
#[cfg(unix)]
pub mod client;
mod confirm;
#[cfg(unix)]
pub mod control;
mod emergency;
pub mod facts;
pub mod fake;
mod files;
pub mod load;
pub mod notice;
#[cfg(unix)]
mod notify;
pub mod options;
pub mod orders;
pub mod os;
#[cfg(unix)]
mod peer;
#[cfg(unix)]
mod print;
pub mod profiles;
pub mod protocol;
mod remap;
#[cfg(unix)]
mod say;
mod sent;
mod service;
pub mod session;
#[cfg(unix)]
pub mod supervise;
pub mod trial;
mod unplugged;
#[cfg(unix)]
mod worker;

pub use os::Os;
pub use service::{End, Service, Setup};
