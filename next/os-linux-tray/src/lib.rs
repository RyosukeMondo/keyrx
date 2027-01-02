//! The sign "K" of keyrx on a Linux desktop, and the way to its settings page.
//!
//! The page, its answers, the words, the order of the menu and the pictures are
//! those of Windows and macOS (`keyrx-os-windows-tray`, `next/settings`). Only
//! what differs is here: where the service and its files are, which keyboards
//! there are, how the one permission is asked for, and how a desktop shows a
//! sign (StatusNotifierItem). A desktop without signs, as GNOME comes, has the
//! same actions at the entry "KeyRx" in its list of programs.
//!
//! This program never sees a key. It asks the service like any other program.
#![forbid(unsafe_code)]
#![cfg(target_os = "linux")]

pub mod boards;
pub mod desktop;
pub mod menu;
#[cfg(feature = "viewer")]
pub mod page;
pub mod permission;
pub mod service;
pub mod sign;

use keyrx_os_windows_tray::words::Words;

/// The language of the desktop.
#[must_use]
pub fn words() -> Words {
    let set = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
    let language = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(set);
    let japanese = language.is_some_and(|l| l.starts_with("ja"));
    Words { japanese }
}
