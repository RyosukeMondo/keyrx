//! Measures how Windows orders its two views of one key stroke: the low-level
//! keyboard hook, which can stop a key but does not know the keyboard, and Raw
//! Input, which knows the keyboard but cannot stop the key.
//!
//! Everything that decides or counts is here and runs on any system. Only
//! `windows` talks to Windows. The question and the test steps are in
//! `docs/rebuild/24-windows-keyboards.md`.
#![deny(unsafe_code)]

pub mod correlator;
pub mod pair;
pub mod report;
pub mod simulate;
mod streams;
pub mod stroke;
pub mod swallow;
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod windows;

/// Microseconds since the start of the run.
pub type Micros = u64;
