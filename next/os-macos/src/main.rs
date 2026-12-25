//! The program `keyrx` on macOS, for a terminal.
#![forbid(unsafe_code)]

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    keyrx_os_macos::macos::main()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This program is for macOS.");
}
