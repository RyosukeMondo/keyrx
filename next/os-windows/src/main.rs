//! The program `keyrx` on Windows, for a terminal.
#![forbid(unsafe_code)]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    keyrx_os_windows::windows::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This program is for Windows.");
}
