//! The service: it is another program, started by systemd for this user.

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use keyrx_host::client::Client;
use keyrx_host::options::Folders;
use keyrx_host::protocol::{Answer, Ask, Body, Fault, Mode, Status};
use keyrx_host::unix::Unix;
use keyrx_os_windows_tray::viewer::menu_source;
use keyrx_os_windows_tray::words::Words;

const TRY_AGAIN: Duration = Duration::from_secs(2);
/// Until a service that was started answers.
const TIME_TO_START: Duration = Duration::from_secs(15);

/// As the command `keyrx` finds them, with the same variables.
#[must_use]
pub fn folders() -> Folders {
    let set = |name| std::env::var_os(name).map(PathBuf::from);
    Folders {
        socket: set("KEYRX_SOCKET"),
        profiles: set("KEYRX_PROFILES"),
        state: set("KEYRX_STATE"),
    }
}

/// # Errors
///
/// When no service of this user answers.
pub fn connect() -> std::io::Result<Client> {
    folders().connect(&Unix).map_err(std::io::Error::other)
}

/// Why nothing can be asked, and what helps.
#[must_use]
pub fn no_answer(words: Words) -> String {
    let start = words.shared("start");
    if words.japanese {
        format!("変換のサービスが止まっています。K のメニュー、またはアプリの一覧の「KeyRx」を右クリックして「{start}」を選んでください。")
    } else {
        format!("The service is stopped. Choose \"{start}\" in the menu of the K, or with a right click on KeyRx in the list of programs.")
    }
}

fn said(fault: &Fault) -> String {
    let problems = fault.problems.iter().map(ToString::to_string);
    let lines = std::iter::once(fault.message.clone()).chain(problems);
    lines.collect::<Vec<_>>().join("\n")
}

fn answer(client: &mut Client, ask: Ask) -> Result<Answer, String> {
    match client.ask(ask).map_err(|e| e.to_string())?.body {
        Body::Ok(answer) => Ok(answer),
        Body::Error(fault) => Err(said(&fault)),
    }
}

/// # Errors
///
/// What the service says, or that there is none.
pub fn ask(ask: Ask, words: Words) -> Result<Answer, String> {
    let stops = ask == Ask::Stop;
    let mut client = connect().map_err(|_| no_answer(words))?;
    match answer(&mut client, ask) {
        // It may be gone before its answer is out.
        Err(_) if stops && connect().is_err() => Ok(Answer::Done),
        answer => answer,
    }
}

fn user() -> Option<String> {
    let me = nix::unistd::User::from_uid(nix::unistd::geteuid()).ok()??;
    Some(me.name)
}

/// The file may also be there for other settings alone.
fn names_a_keyboard(settings: &str) -> bool {
    let mut values = settings
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("KEYRX_KEYBOARD="));
    values
        .next_back()
        .is_some_and(|name| !name.trim().trim_matches('"').is_empty())
}

/// Whether the one permission was given: see `keyrx-setup`.
#[must_use]
pub fn is_allowed() -> bool {
    let settings = |name| std::fs::read_to_string(format!("/etc/keyrx/{name}.conf")).ok();
    user()
        .and_then(settings)
        .is_some_and(|text| names_a_keyboard(&text))
}

/// Starts the unit of this user. The rule in `keyrx-polkit.rules` lets a user
/// who sits at the computer do that; without it the desktop asks.
///
/// # Errors
///
/// What systemd says.
pub fn start() -> Result<(), String> {
    let name = user().ok_or("this user has no name")?;
    let unit = format!("keyrx@{name}.service");
    let done = Command::new("systemctl").args(["start", &unit]).output();
    let done = done.map_err(|e| format!("systemctl: {e}"))?;
    if done.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&done.stderr).trim().to_owned())
}

/// The first layout of a new user is used at once, as on the other systems.
/// Waits for a service that was just started.
///
/// # Errors
///
/// When it does not answer, or what is wrong with the file.
pub fn use_first_layout() -> Result<(), String> {
    let until = Instant::now() + TIME_TO_START;
    let mut client = loop {
        match connect() {
            Ok(client) => break client,
            Err(e) if Instant::now() > until => return Err(e.to_string()),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    let Answer::Status(status) = answer(&mut client, Ask::Status)? else {
        return Ok(());
    };
    if status.mode != Mode::NoProfile {
        return Ok(());
    }
    let folder = folders().profiles()?;
    match menu_source(&folder, &mut client, None).map_err(|e| said(&e))? {
        Some((_, reload)) => answer(&mut client, reload).map(|_| ()),
        None => Ok(()),
    }
}

/// Tells every change of the status, and `None` while no service answers, for
/// as long as `tell` wants to hear it.
pub fn follow(mut tell: impl FnMut(Option<Status>) -> bool) {
    loop {
        if let Ok(mut client) = connect() {
            if client.say(Ask::News).is_ok() {
                while let Ok(reply) = client.hear(None) {
                    if let Body::Ok(Answer::News { status }) = reply.body {
                        if !tell(Some(status)) {
                            return;
                        }
                    }
                }
            }
        }
        if !tell(None) {
            return;
        }
        std::thread::sleep(TRY_AGAIN);
    }
}

#[cfg(test)]
mod tests {
    use super::names_a_keyboard;

    #[test]
    fn only_a_keyboard_is_the_permission() {
        assert!(names_a_keyboard(
            "RUST_LOG=debug\nKEYRX_KEYBOARD=\"A \\\"B\\\"\"\n"
        ));
        for none in [
            "",
            "RUST_LOG=debug",
            "#KEYRX_KEYBOARD=A",
            "KEYRX_KEYBOARD=\"\"",
        ] {
            assert!(!names_a_keyboard(none), "{none}");
        }
    }
}
