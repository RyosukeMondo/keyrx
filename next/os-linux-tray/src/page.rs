//! The settings page, the same as on Windows and macOS, in the browser.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use keyrx_os_windows_tray::viewer::{Boards, Cancellation, Consent, Viewer, ASSETS};

use keyrx_os_windows_tray::words::Words;

use crate::boards::Mine;
use crate::service;

/// A desktop without a program of its own for this runs the browser inside
/// `xdg-open`, which then stays. What has not failed until then works.
const PATIENCE: Duration = Duration::from_secs(1);

fn browser(url: &str) -> bool {
    let mut open = Command::new("xdg-open");
    open.arg(url).stdin(Stdio::null()).stdout(Stdio::null());
    let Ok(mut open) = open.stderr(Stdio::null()).spawn() else {
        return false;
    };
    let until = Instant::now() + PATIENCE;
    while Instant::now() < until {
        match open.try_wait() {
            Ok(Some(code)) => return code.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => return false,
        }
    }
    std::thread::spawn(move || open.wait());
    true
}

/// Opens the page and answers it until it is closed.
///
/// # Errors
///
/// When there is no folder for the layouts or no browser.
pub fn serve() -> Result<(), String> {
    serve_to(browser, Mine)
}

/// The same for another browser and other keyboards.
///
/// # Errors
///
/// As [`serve`].
pub fn serve_to(
    open: impl FnOnce(&str) -> bool,
    boards: impl Boards + 'static,
) -> Result<(), String> {
    let folder = service::folders().profiles()?;
    // The service has no more rights than this user, so nothing has to be
    // allowed here.
    let nobody = None::<fn(Consent, Cancellation) -> bool>;
    // The page is in Japanese only.
    let words = Words { japanese: true };
    let connect =
        move || service::connect().map_err(|_| std::io::Error::other(service::no_answer(words)));
    let page = Viewer::new(folder, connect, nobody).with_boards(boards);
    let answer =
        move |path: &str, attempt, revision, data: &str| page.handle(path, attempt, revision, data);
    keyrx_settings::serve(open, ASSETS, answer).map_err(|e| e.to_string())
}
