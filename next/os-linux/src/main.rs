//! The program `keyrx` on Linux.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    use keyrx_host::{cli, load::ConfigFiles};
    use keyrx_os_linux::{keyboards, prepare, Linux};

    cli::main(&cli::System {
        open: Linux::open,
        list: keyboards,
        prepare,
        loader: std::sync::Arc::new(ConfigFiles),
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("This program is for Linux.");
}
