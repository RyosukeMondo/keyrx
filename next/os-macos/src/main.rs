//! The program `keyrx` on macOS, for a terminal.
#![forbid(unsafe_code)]

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    // Launch Services starts this exact signed bundle in a fresh process.
    // Read the TCC decision without installing an event tap or asking for access.
    if std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsStr::new("--accessibility-status")])
    {
        let allowed = keyrx_os_macos::macos::look::is_allowed();
        println!("{}", if allowed { "allowed" } else { "denied" });
        return std::process::ExitCode::SUCCESS;
    }
    if std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsStr::new("--request-accessibility")])
    {
        keyrx_os_macos::macos::look::request_access();
        return std::process::ExitCode::SUCCESS;
    }
    keyrx_os_macos::macos::main()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This program is for macOS.");
}
