//! The same program without a window for its text: for the start at sign-in.
#![forbid(unsafe_code)]
#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    keyrx_os_windows::windows::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This program is for Windows.");
}
