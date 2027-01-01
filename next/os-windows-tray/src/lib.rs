//! The sign of keyrx in the notification area of Windows: it starts the service,
//! shows whether it works, and has the few things that are needed every day.
//!
//! Explicit row registration sees only the selected device in its foreground window.
//! The service is another program (`keyrx-os-windows`), and this
//! one talks to it like any other. What needs more trust than the service has,
//! starting programs and asking for the rights of an administrator, is only here.
//!
//! What it says and decides is free of Windows and tested anywhere; the calls are
//! in `windows`. See `docs/rebuild/29-windows-host.md`, "The sign in the tray".
#![deny(unsafe_code)]

pub use keyrx_settings as http;
pub mod picture;
pub mod restarts;
pub mod task;
pub mod view;
pub mod viewer;
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod windows;
pub mod words;
