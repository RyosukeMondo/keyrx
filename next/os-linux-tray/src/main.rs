//! The program `keyrx-tray`.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    use clap::Parser;
    use keyrx_os_linux_tray::menu::Action;
    use keyrx_os_linux_tray::sign;

    /// Shows the sign "K" of keyrx on the desktop. Its menu opens the settings
    /// page and pauses, resumes, starts and stops the service.
    #[derive(Parser)]
    #[command(name = "keyrx-tray", version)]
    struct Options {
        /// Do nothing for a user who has not allowed keyrx to use a keyboard.
        #[arg(long)]
        at_sign_in: bool,
        /// Do this entry of the menu, without the sign.
        #[command(subcommand)]
        action: Option<Once>,
    }

    #[derive(clap::Subcommand)]
    enum Once {
        /// Open the settings page; before that, ask for the permission if it
        /// was never given.
        Open,
        Pause,
        Resume,
        Start,
        /// End the service: the keyboard is plain.
        Stop,
    }

    let options = Options::parse();
    match options.action {
        None => sign::stay(options.at_sign_in),
        Some(Once::Open) => sign::open(),
        Some(Once::Pause) => sign::once(&Action::Pause),
        Some(Once::Resume) => sign::once(&Action::Resume),
        Some(Once::Start) => sign::once(&Action::Start),
        Some(Once::Stop) => sign::once(&Action::Stop),
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("This program is for Linux.");
}
