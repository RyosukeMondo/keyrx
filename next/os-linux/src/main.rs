//! The program `keyrx` on Linux.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    use keyrx_host::cli;
    use keyrx_host::unix::Unix;
    use keyrx_os_linux::{keyboards, prepare, show_notices, watch_session, Linux};

    cli::main(&cli::System {
        open: Linux::open,
        list: keyboards,
        prepare,
        session: watch_session,
        notices: show_notices,
        platform: &Unix,
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("This program is for Linux.");
}
