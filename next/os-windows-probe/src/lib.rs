//! Measures how Windows orders its two views of one key stroke: the low-level
//! keyboard hook, which can stop a key but does not know the keyboard, and Raw
//! Input, which knows the keyboard but cannot stop the key.
//!
//! What is told, counted and decided is here and runs on any system. Only
//! `windows` talks to Windows. The number of a key exists in `code` alone; no
//! other module can read it. Why, and the safety of the program:
//! `docs/rebuild/24-windows-keyboards.md`.
#![deny(unsafe_code)]

pub mod brake;
pub mod code;
pub mod file;
pub mod guide;
pub mod record;
pub mod result;
mod shelf;
pub mod step;
pub mod tally;
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod windows;

/// Microseconds since the start of the program.
pub type Micros = u64;
