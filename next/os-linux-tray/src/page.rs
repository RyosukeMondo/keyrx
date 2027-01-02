//! The settings page, the same as on Windows and macOS, in the browser.

use std::sync::atomic::{AtomicBool, Ordering};

use keyrx_os_windows_tray::viewer::{Boards, Cancellation, Consent, Viewer, ASSETS};

use keyrx_os_windows_tray::words::Words;

use crate::boards::Mine;
use crate::{desktop, service};

/// In both languages: it is also for a desktop that could not show the page.
const NO_PAGE: &str =
    "ブラウザで設定画面を開けませんでした。\nThe browser did not open the settings page.";

/// Opens the page and answers it until it is closed.
///
/// # Errors
///
/// When there is no folder for the layouts or no browser.
pub fn serve() -> Result<(), String> {
    serve_to(|url: &str| desktop::show(url), Mine)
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
    // A browser may fail after it was started, and nobody would say so.
    let came = AtomicBool::new(false);
    let answer = |path: &str, attempt, revision, data: &str| {
        came.store(true, Ordering::Relaxed);
        page.handle(path, attempt, revision, data)
    };
    keyrx_settings::serve(open, ASSETS, answer).map_err(|e| e.to_string())?;
    if came.load(Ordering::Relaxed) {
        Ok(())
    } else {
        Err(NO_PAGE.into())
    }
}
