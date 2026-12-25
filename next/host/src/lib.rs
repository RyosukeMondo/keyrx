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

pub mod answers;
pub mod beat;
mod board;
pub mod choice;
pub mod cli;
pub mod client;
mod confirm;
pub mod control;
mod emergency;
mod explained;
pub mod fake;
mod files;
pub mod in_front;
pub mod last_look;
pub mod load;
mod memory;
pub mod notice;
mod off;
pub mod options;
pub mod orders;
pub mod os;
pub mod others;
pub mod platform;
mod print;
pub mod profiles;
pub mod protocol;
mod remap;
mod say;
mod sent;
mod service;
pub mod session;
pub mod supervise;
pub mod trial;
#[cfg(unix)]
pub mod unix;
mod worker;

pub use keyrx_journal::facts;
pub use os::Os;
pub use service::{End, Service, Setup};
