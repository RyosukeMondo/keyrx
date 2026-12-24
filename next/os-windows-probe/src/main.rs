//! `keyrx-os-windows-probe`: see `docs/rebuild/24-windows-keyboards.md`.
//! Takes no arguments; everything is said and done in its window.
#![forbid(unsafe_code)]
#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    keyrx_os_windows_probe::windows::run();
    #[cfg(not(windows))]
    eprintln!("This program measures Windows and runs only there.");
}
