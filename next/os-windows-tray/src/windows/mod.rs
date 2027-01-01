//! The calls to Windows, and how the parts work together.
pub(crate) mod keyboard;

mod raised;
mod service;
mod sign;
mod start;
#[cfg(feature = "viewer")]
mod viewer;
mod yamy;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use keyrx_host::options::Folders;
use keyrx_host::platform::Platform as _;
use keyrx_host::protocol::{Ask, Mode, Reason, Status};
use keyrx_os_windows::windows::look::is_raised;
use keyrx_os_windows::windows::Pc;

use crate::picture::Look;
use crate::restarts::Restarts;
use crate::view::{view, View, YAMY};
use crate::words::{Entry, Words};

/// What the parts share.
pub struct App {
    pub words: Words,
    status: Mutex<Option<Status>>,
    restarts: Mutex<Restarts>,
    /// It is not started again until the user asks for it.
    gave_up: AtomicBool,
    asked: Condvar,
    /// The sign goes away, or the user signs out.
    leaving: AtomicBool,
    greeted: AtomicBool,
}

static APP: OnceLock<App> = OnceLock::new();

/// Files beside the memory of the service, each a yes by being there.
mod mark {
    /// With the rights of an administrator the start cannot be switched off
    /// without asking for them; then the sign leaves at once.
    pub const NOT_AT_SIGN_IN: &str = "not-at-sign-in";
    /// The user started it, whatever the mark above says.
    pub const BY_HAND: &str = "started-by-hand";
    /// The user went back to yamy, and with that the start was switched off.
    pub const WENT_BACK: &str = "went-back";
}

const AT_SIGN_IN: &str = "--at-sign-in";

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn no_folders() -> Folders {
    Folders {
        socket: None,
        profiles: None,
        state: None,
    }
}

fn in_state(name: &str) -> Option<PathBuf> {
    no_folders().state().ok().map(|folder| folder.join(name))
}

fn is_marked(name: &str) -> bool {
    in_state(name).is_some_and(|path| path.exists())
}

fn mark(name: &str, on: bool) {
    let Some(path) = in_state(name) else { return };
    // Whoever reads it takes a missing file for a no.
    let _ = if on {
        let folder = path.parent().map(std::fs::create_dir_all);
        folder.transpose().and_then(|_| std::fs::write(&path, ""))
    } else {
        std::fs::remove_file(&path)
    };
}

/// The program `keyrx-tray`.
#[must_use]
pub fn main() -> ExitCode {
    let words = Words {
        japanese: start::is_japanese(),
    };
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let done = match arguments.as_slice() {
        ["--quit"] => sign::end_running(),
        ["--raise", on, user, rest @ ..] => {
            let end_yamy = rest.contains(&"--end-yamy");
            raised::change(*on == "on", user, end_yamy, words)
        }
        ["--lower"] => raised::lower_by_asking(),
        ["--end-yamy"] => yamy::end(),
        ["--start-yamy"] => yamy::start(),
        rest => {
            raised::follows(rest);
            return stay(words, rest.contains(&AT_SIGN_IN));
        }
    };
    if done {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn stay(words: Words, at_sign_in: bool) -> ExitCode {
    if is_raised() {
        let by_hand = is_marked(mark::BY_HAND);
        mark(mark::BY_HAND, false);
        if is_marked(mark::NOT_AT_SIGN_IN) && !by_hand {
            return ExitCode::SUCCESS;
        }
    } else if raised::is_set_up() {
        // The other copy does the work, with its rights.
        if !sign::show_running() {
            mark(mark::BY_HAND, !at_sign_in);
            raised::start(words);
        }
        return ExitCode::SUCCESS;
    }
    let Some(_only) = start::only_one() else {
        sign::show_running();
        return ExitCode::SUCCESS;
    };
    if is_marked(mark::WENT_BACK) {
        mark(mark::WENT_BACK, false);
        let _ = set_at_sign_in(true);
    }
    let app = APP.get_or_init(|| App {
        words,
        status: Mutex::default(),
        restarts: Mutex::default(),
        gave_up: AtomicBool::new(false),
        asked: Condvar::new(),
        leaving: AtomicBool::new(false),
        greeted: AtomicBool::new(false),
    });
    if let Err(e) = sign::stay(app, || {
        std::thread::spawn(|| service::follow(app));
    }) {
        start::say(words, &format!("{}\n{e}", words.failed()));
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn is_at_sign_in() -> bool {
    if is_raised() {
        !is_marked(mark::NOT_AT_SIGN_IN)
    } else {
        Pc.at_sign_in(None).unwrap_or(false)
    }
}

fn set_at_sign_in(on: bool) -> Result<(), String> {
    if is_raised() {
        mark(mark::NOT_AT_SIGN_IN, !on);
        return Ok(());
    }
    Pc.at_sign_in(Some(on)).map(|_| ())
}

impl App {
    fn view(&self) -> View {
        let gave_up = self.gave_up.load(Ordering::Acquire);
        view(lock(&self.status).as_ref(), gave_up, self.words)
    }

    fn is_leaving(&self) -> bool {
        self.leaving.load(Ordering::Acquire)
    }

    /// The service said something, or is gone.
    fn news(&'static self, status: Option<Status>) {
        let first = status.is_some() && !self.greeted.swap(true, Ordering::AcqRel);
        let before = std::mem::replace(&mut *lock(&self.status), status.clone());
        sign::update(self);
        let mode = |of: &Option<Status>| of.as_ref().map(|status| status.mode);
        if mode(&before) != mode(&status) {
            if let Some(text) = status.as_ref().and_then(|s| self.words.turned_off(s.mode)) {
                sign::tell(self, &text);
            }
        }
        if let Some(status) = status.filter(|_| first) {
            std::thread::spawn(move || self.greet(&status));
        }
    }

    /// Once, when the service answers for the first time.
    fn greet(&'static self, status: &Status) {
        let changed = |r: &Reason| matches!(r, Reason::KeptChanged { .. });
        if status.profile.is_none() && !self.use_settings(None) {
            return;
        }
        if status.other_remappers.iter().any(|other| other == YAMY) {
            if start::ask(self.words, self.words.yamy_runs()) {
                self.end_yamy();
            }
        } else if status.reasons.iter().any(changed) {
            sign::tell(self, self.words.settings_changed());
        } else if matches!(status.mode, Mode::Remapping | Mode::NoProfile) {
            sign::tell(self, self.words.runs());
        }
    }

    /// Reads the settings file again. Whatever is wrong is said in a window.
    fn use_settings(&self, recovery: Option<u64>) -> bool {
        let words = self.words;
        match service::use_settings(recovery) {
            Ok(()) => return true,
            Err(service::Wrong::None(folder)) => {
                start::say(words, &format!("{}\n\n{folder}", words.no_settings()));
            }
            Err(service::Wrong::Applied(why)) => {
                let text = words.pick(
                    "The new settings are active, but could not be saved for the next start.",
                    "新しい設定で動いていますが、次の起動用の控えを保存できませんでした。",
                );
                start::say(words, &format!("{text}\n\n{why}"));
            }
            Err(service::Wrong::Said(why)) => {
                start::say(words, &format!("{}\n\n{why}", words.settings_are_wrong()));
            }
        }
        false
    }

    /// Asks the service; what fails is said in a window.
    fn ask(&self, ask: Ask) {
        if let Err(why) = service::ask(ask) {
            start::say(self.words, &format!("{}\n\n{why}", self.words.failed()));
        }
    }

    fn end_yamy(&'static self) {
        let words = self.words;
        yamy::remember();
        let ended = if yamy::is_out_of_reach() {
            if start::ask(words, words.yamy_was_raised()) {
                // This sign goes, and the one with the rights comes.
                return raised::change_by_asking(words, true);
            }
            raised::ask_for(&["--end-yamy"]) == Some(true)
        } else {
            yamy::end()
        };
        if ended {
            self.wait_until_on();
            sign::tell(self, words.runs());
        } else {
            start::say(words, words.yamy_stays());
        }
    }

    /// The service sees by itself, a moment later, that yamy is gone.
    fn wait_until_on(&self) {
        const MOST: u32 = 100;
        let is_on = || self.view().look == Look::On;
        for _ in (0..MOST).take_while(|_| !is_on()) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn go_back_to_yamy(&self) {
        if let Err(why) = set_at_sign_in(false) {
            start::say(self.words, &why);
        }
        mark(mark::WENT_BACK, true);
        self.leaving.store(true, Ordering::Release);
        let _ = service::ask(Ask::Stop);
        yamy::start_as_before();
        sign::go();
    }

    /// Does what was chosen in the menu, on a thread of its own.
    fn choose(&'static self, entry: Entry) {
        let words = self.words;
        match entry {
            Entry::Pause => self.ask(Ask::Pause),
            Entry::Resume if self.gave_up.swap(false, Ordering::AcqRel) => {
                lock(&self.restarts).forget();
                self.asked.notify_all();
            }
            Entry::Resume => self.ask(Ask::Resume),
            Entry::Reload(recovery) => {
                if self.use_settings(recovery) {
                    sign::tell(self, words.settings_are_read());
                }
            }
            #[cfg(feature = "viewer")]
            Entry::ViewSettings => viewer::open(words),
            Entry::OpenSettings => match service::settings_file() {
                Ok(file) => start::edit(&file),
                Err(reason) => {
                    let text = words.pick(
                        "Could not open the source file.",
                        "元のファイルを開けませんでした。",
                    );
                    start::say(words, &format!("{text}\n\n{reason}"));
                }
            },
            Entry::AtSignIn => {
                if let Err(why) = set_at_sign_in(!is_at_sign_in()) {
                    start::say(words, &why);
                }
            }
            Entry::Raised if is_raised() => raised::lower_this(),
            Entry::Raised => {
                if start::ask(words, words.ask_raised()) {
                    raised::change_by_asking(words, false);
                }
            }
            Entry::BackToYamy => self.go_back_to_yamy(),
            Entry::EndYamy => self.end_yamy(),
            Entry::Quit => {
                self.leave();
                sign::go();
            }
        }
    }

    /// The service gives the plain keyboard back and ends.
    fn leave(&self) {
        self.leaving.store(true, Ordering::Release);
        self.asked.notify_all();
        let _ = service::ask(Ask::Stop);
    }

    /// Waits until the user asks for the service again.
    fn wait_to_be_asked(&self) {
        let mut restarts = lock(&self.restarts);
        while self.gave_up.load(Ordering::Acquire) && !self.is_leaving() {
            let waited = self.asked.wait_timeout(restarts, Duration::from_secs(1));
            restarts = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}
