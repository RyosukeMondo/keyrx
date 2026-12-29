//! The service: it is started, followed, and asked.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use keyrx_host::client::Client;
use keyrx_host::load::ENDINGS;
use keyrx_host::platform::Platform as _;
use keyrx_host::protocol::{Answer, Ask, Body, Fault, Reply};
use keyrx_os_windows::windows::Pc;

use super::{lock, no_folders, sign, App};

/// The service without a window for its text; it lies beside this program.
const PROGRAM: &str = "keyrx-background.exe";
/// A service that was started needs some time until it answers.
const TIME_TO_START: Duration = Duration::from_secs(10);
const TRY_AGAIN: Duration = Duration::from_millis(150);

fn connect() -> std::io::Result<Client> {
    let place = Pc.usual_socket();
    let place = place.ok_or_else(|| std::io::Error::other("Windows does not say who this is"))?;
    Ok(Client::over(Pc.connect(&place)?))
}

fn said(fault: &Fault) -> String {
    let problems = fault.problems.iter().map(ToString::to_string);
    let lines: Vec<String> = std::iter::once(fault.message.clone())
        .chain(problems)
        .collect();
    lines.join("\n")
}

fn answer(reply: std::io::Result<Reply>) -> Result<Answer, String> {
    match reply.map_err(|e| e.to_string())?.body {
        Body::Ok(answer) => Ok(answer),
        Body::Error(fault) => Err(said(&fault)),
    }
}

/// # Errors
///
/// What the service or Windows says.
pub fn ask(ask: Ask) -> Result<Answer, String> {
    answer(connect().map_err(|e| e.to_string())?.ask(ask))
}

/// Why no settings are used.
pub enum Wrong {
    /// There is no file in this folder.
    None(String),
    Said(String),
}

/// Reads the settings file again and uses it from now on. There is no trial: the
/// user asked for this very file, and the emergency keys always work.
///
/// # Errors
///
/// Then the settings from before stay.
pub fn use_settings() -> Result<(), Wrong> {
    let mut client = connect().map_err(|e| Wrong::Said(e.to_string()))?;
    let mut ask = |ask| answer(client.ask(ask)).map_err(Wrong::Said);
    let Answer::Profiles { profiles } = ask(Ask::Profiles)? else {
        return Err(Wrong::Said(String::new()));
    };
    let used = profiles.iter().find(|p| p.in_use).or(profiles.first());
    let Some(profile) = used.map(|p| p.name.clone()) else {
        let folder = no_folders().profiles().map_err(Wrong::Said)?;
        let _ = std::fs::create_dir_all(&folder);
        return Err(Wrong::None(folder.display().to_string()));
    };
    ask(Ask::Use { profile })?;
    ask(Ask::Keep).map(|_| ())
}

/// The file of the settings that are used, or of the first ones there are.
///
/// # Errors
///
/// The folder that has none.
pub fn settings_file() -> Result<PathBuf, String> {
    let folder = no_folders().profiles()?;
    let profiles = match ask(Ask::Profiles) {
        Ok(Answer::Profiles { profiles }) => profiles,
        _ => Vec::new(),
    };
    let used = profiles.iter().find(|p| p.in_use).or(profiles.first());
    // Two files of one name have the ending in the name already.
    let files = used.map(|p| {
        [
            folder.join(format!("{}.{}", p.name, p.form)),
            folder.join(&p.name),
        ]
    });
    let file = files.into_iter().flatten().find(|file| file.is_file());
    let first = || {
        let files = std::fs::read_dir(&folder)
            .ok()?
            .flatten()
            .map(|entry| entry.path());
        let ours = |file: &PathBuf| {
            file.extension()
                .is_some_and(|e| ENDINGS.iter().any(|ours| e == *ours))
        };
        files.into_iter().find(ours)
    };
    file.or_else(first)
        .ok_or_else(|| folder.display().to_string())
}

fn start() -> std::io::Result<Child> {
    let this = std::env::current_exe()?;
    let program = this.parent().unwrap_or(Path::new("")).join(PROGRAM);
    Command::new(program)
        .args(["run", "--all-keyboards"])
        .spawn()
}

/// Hears every change of the status until the service is gone.
fn listen(app: &'static App, mut client: Client) {
    if client.say(Ask::News).is_err() {
        return;
    }
    while let Ok(reply) = client.hear(None) {
        if let Body::Ok(Answer::News { status }) = reply.body {
            app.news(Some(status));
        }
    }
}

/// Keeps the service running, for as long as this program does.
pub fn follow(app: &'static App) {
    let mut child = begin();
    while !app.is_leaving() {
        if let Ok(client) = connect() {
            listen(app, client);
            app.news(None);
            if app.is_leaving() {
                return;
            }
        }
        let asked_for = match &mut child {
            Some((child, since)) => match child.try_wait() {
                // Another program asked it to stop, or it cannot work at all.
                Ok(Some(code)) => code.success(),
                _ if since.elapsed() < TIME_TO_START => {
                    std::thread::sleep(TRY_AGAIN);
                    continue;
                }
                _ => false,
            },
            None => false,
        };
        let wait = (!asked_for).then(|| {
            // Nobody else knows any more what the rules held down.
            keyrx_os_windows::windows::let_go();
            lock(&app.restarts).wait(Instant::now())
        });
        if let Some(Some(wait)) = wait {
            std::thread::sleep(wait);
            child = if app.is_leaving() { None } else { begin() };
            continue;
        }
        app.gave_up.store(true, Ordering::Release);
        sign::update(app);
        if !asked_for {
            sign::tell(app, app.words.stays_off());
        }
        app.wait_to_be_asked();
        sign::update(app);
        child = if app.is_leaving() { None } else { begin() };
    }
}

/// Starts the service, unless there is one.
fn begin() -> Option<(Child, Instant)> {
    if connect().is_ok() {
        return None;
    }
    start().ok().map(|child| (child, Instant::now()))
}
