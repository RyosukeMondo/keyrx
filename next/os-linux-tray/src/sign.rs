//! The sign on the desktop, by the protocol StatusNotifierItem.

use std::fs::{File, TryLockError};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use keyrx_host::notice::{Show, Text};
use keyrx_host::protocol::{Ask, Mode, Status};
use keyrx_os_windows_tray::picture::draw;
use keyrx_os_windows_tray::words::Words;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, StandardItem, Submenu};

use crate::menu::{face, lines, problems, Action, Line, State};
use crate::{permission, service};

/// Desktops take the size that fits.
const SIZES: [u16; 5] = [16, 22, 24, 32, 48];
const SECONDS: u32 = 12;

type Notices = Arc<Mutex<Show>>;

fn tell(notices: &Notices, title: &str, body: &str) -> bool {
    let text = Text {
        title: title.into(),
        body: body.into(),
        seconds: SECONDS,
    };
    notices.lock().unwrap_or_else(PoisonError::into_inner)(Some(&text))
}

struct Sign {
    words: Words,
    state: State,
    /// What was chosen is done by another thread: this one answers the desktop.
    chosen: Sender<Action>,
}

impl ksni::Tray for Sign {
    /// A click opens the menu, as on Windows and macOS.
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "keyrx".into()
    }

    fn title(&self) -> String {
        "KeyRx".into()
    }

    fn category(&self) -> ksni::Category {
        ksni::Category::Hardware
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let (look, _) = face(&self.state, self.words);
        let one = |size: u16| ksni::Icon {
            width: size.into(),
            height: size.into(),
            // Windows wants blue first, a desktop here wants it last.
            data: draw(look, size)
                .into_iter()
                .flat_map(|[blue, green, red, cover]| [cover, red, green, blue])
                .collect(),
        };
        SIZES.map(one).into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: face(&self.state, self.words).1,
            ..ksni::ToolTip::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        lines(&self.state, self.words)
            .into_iter()
            .map(item)
            .collect()
    }
}

fn item(line: Line) -> MenuItem<Sign> {
    // One `_` belongs to the next letter, as a key for it.
    let label = |text: String| text.replace('_', "__");
    match line {
        Line::Between => MenuItem::Separator,
        Line::Text(text) => StandardItem {
            label: label(text),
            enabled: false,
            ..StandardItem::default()
        }
        .into(),
        Line::Do(text, action) => StandardItem {
            label: label(text),
            activate: Box::new(move |sign: &mut Sign, _| {
                let _ = sign.chosen.send(action.clone());
            }),
            ..StandardItem::default()
        }
        .into(),
        Line::More(text, lines) => Submenu {
            label: label(text),
            submenu: lines.into_iter().map(item).collect(),
            ..Submenu::default()
        }
        .into(),
    }
}

fn keyboards() -> Vec<String> {
    let found = keyrx_os_linux::keyboards().unwrap_or_default();
    found.into_iter().map(|k| k.name).collect()
}

fn look(status: Option<Status>) -> State {
    let allowed = status.is_some() || service::is_allowed();
    State {
        // Only asked for while there is something to choose.
        keyboards: if allowed { Vec::new() } else { keyboards() },
        status,
        allowed,
    }
}

/// The lock ends with this process, whatever ends that.
fn only_one() -> Option<File> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from)?;
    let folder = folder.join("keyrx-next");
    let mut make = std::fs::DirBuilder::new();
    make.recursive(true).mode(0o700).create(&folder).ok()?;
    let mut how = File::options();
    how.create(true).truncate(false).write(true).mode(0o600);
    let file = how.open(folder.join("tray.lock")).ok()?;
    match file.try_lock() {
        Ok(()) => Some(file),
        Err(TryLockError::WouldBlock | TryLockError::Error(_)) => None,
    }
}

/// Shows the sign until the user hides it or signs out.
#[must_use]
pub fn stay(at_sign_in: bool) -> ExitCode {
    let state = look(None);
    if at_sign_in && !state.allowed && service::connect().is_err() {
        return ExitCode::SUCCESS;
    }
    let Some(_only) = only_one() else {
        return ExitCode::SUCCESS;
    };
    let words = crate::words();
    let (chosen, choices) = channel();
    let sign = Sign {
        words,
        state,
        chosen,
    };
    // The desktop may still be starting, or may get signs later.
    let sign = match sign.assume_sni_available(true).spawn() {
        Ok(sign) => sign,
        Err(error) => {
            eprintln!("keyrx-tray: {error}");
            return ExitCode::FAILURE;
        }
    };
    let notices: Notices = Arc::new(Mutex::new(keyrx_os_linux::show_notices()));
    let (follower, teller) = (sign.clone(), Arc::clone(&notices));
    std::thread::spawn(move || follow(&follower, &teller, words));
    for action in choices {
        if action == Action::Quit {
            sign.shutdown().wait();
            return ExitCode::SUCCESS;
        }
        let (sign, notices) = (sign.clone(), Arc::clone(&notices));
        // The page is answered by its thread for as long as it is open.
        std::thread::spawn(move || {
            act(&action, &notices, words);
            if matches!(action, Action::Allow(_)) {
                sign.update(|s| s.state = look(s.state.status.take()));
            }
        });
    }
    ExitCode::SUCCESS
}

fn follow(sign: &Handle<Sign>, notices: &Notices, words: Words) {
    let mut before: Option<Mode> = None;
    service::follow(|status| {
        let mode = status.as_ref().map(|s| s.mode);
        let state = look(status);
        // `None`: the sign is gone, and with it this thread.
        let shown = sign.update(|s| s.state = state);
        if mode != before {
            match mode.and_then(|mode| words.turned_off(mode)) {
                Some(text) => tell(notices, "KeyRx", &text),
                // Some desktops leave it until somebody takes it away.
                None => notices.lock().unwrap_or_else(PoisonError::into_inner)(None),
            };
            before = mode;
        }
        shown.is_some()
    });
}

/// Does one entry. What fails is said on the screen, or else to whoever
/// started this program.
fn act(action: &Action, notices: &Notices, words: Words) -> bool {
    let done = match action {
        Action::Pause => service::ask(Ask::Pause, words).map(|_| ()),
        Action::Resume => service::ask(Ask::Resume, words).map(|_| ()),
        Action::Start => service::start(),
        Action::Stop => service::ask(Ask::Stop, words).map(|_| ()),
        Action::Allow(keyboard) => permission::ask_for(keyboard, words).map(|_| ()),
        Action::Folder => service::folders().profiles().and_then(|folder| {
            let _ = std::fs::create_dir_all(&folder);
            let open = Command::new("xdg-open").arg(folder).spawn();
            open.map(|_| ()).map_err(|e| format!("xdg-open: {e}"))
        }),
        Action::Problem => {
            let status = service::ask(Ask::Status, words);
            return status.is_ok_and(|answer| match answer {
                keyrx_host::protocol::Answer::Status(status) => {
                    tell(notices, words.shared("problem"), &problems(&status))
                }
                _ => false,
            });
        }
        #[cfg(feature = "viewer")]
        Action::Layout => crate::page::serve(),
        #[cfg(not(feature = "viewer"))]
        Action::Layout => Err("this keyrx-tray was built without the settings page".into()),
        Action::Quit => Ok(()),
    };
    let Err(why) = done else { return true };
    if !tell(notices, words.failed(), &why) {
        eprintln!("keyrx-tray: {why}");
    }
    false
}

fn code(done: bool) -> ExitCode {
    if done {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// One entry of the menu, for a desktop without signs.
#[must_use]
pub fn once(action: &Action) -> ExitCode {
    let notices = Arc::new(Mutex::new(keyrx_os_linux::show_notices()));
    code(act(action, &notices, crate::words()))
}

/// What "KeyRx" in the list of programs does.
#[must_use]
pub fn open() -> ExitCode {
    let words = crate::words();
    let notices = Arc::new(Mutex::new(keyrx_os_linux::show_notices()));
    if service::connect().is_err() && !service::is_allowed() {
        match permission::ask(&keyboards(), words) {
            Ok(true) => {}
            Ok(false) => return ExitCode::SUCCESS,
            Err(why) => {
                if !tell(&notices, words.failed(), &why) {
                    eprintln!("keyrx-tray: {why}");
                }
                return ExitCode::FAILURE;
            }
        }
    }
    show_sign();
    code(act(&Action::Layout, &notices, words))
}

/// From now on and not only from the next sign-in. One that is there stays.
fn show_sign() {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let mut sign = Command::new(program);
    sign.stdin(Stdio::null()).stdout(Stdio::null());
    if let Ok(mut child) = sign.stderr(Stdio::null()).spawn() {
        std::thread::spawn(move || child.wait());
        // It takes the lock, or sees that it is taken, before the page opens.
        std::thread::sleep(Duration::from_millis(50));
    }
}
