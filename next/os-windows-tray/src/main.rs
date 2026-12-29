//! The program `keyrx-tray`.
#![forbid(unsafe_code)]
#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    keyrx_os_windows_tray::windows::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This program is for Windows.");
}
