//! The service: it is started, followed, and asked.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use keyrx_host::client::Client;
use keyrx_host::platform::Platform as _;
use keyrx_host::protocol::{Answer, Ask, Body, Fault, Reason, Reply};
use keyrx_os_windows::windows::Pc;

use super::{lock, no_folders, sign, App};

/// The service without a window for its text; it lies beside this program.
const PROGRAM: &str = "keyrx-background.exe";
/// A service that was started needs some time until it answers.
const TIME_TO_START: Duration = Duration::from_secs(10);
const TRY_AGAIN: Duration = Duration::from_millis(150);

pub(super) fn connect() -> std::io::Result<Client> {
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
    Applied(String),
}

/// Read only the source of the running profile. The host checks that
/// neither a newer profile nor an emergency stop intervened.
///
/// # Errors
///
/// The service explains the problem, including a failure to keep a change.
pub fn use_settings(recovery: Option<u64>) -> Result<(), Wrong> {
    let folder = no_folders().profiles().map_err(Wrong::Said)?;
    let mut client = connect().map_err(|e| Wrong::Said(e.to_string()))?;
    let source = crate::viewer::menu_source(&folder, &mut client, recovery)
        .map_err(|e| Wrong::Said(said(&e)))?;
    let Some((_, request)) = source else {
        let _ = std::fs::create_dir_all(&folder);
        return Err(Wrong::None(folder.display().to_string()));
    };
    let reply = client
        .ask(request)
        .map_err(|e| Wrong::Said(e.to_string()))?;
    match reply.body {
        Body::Error(error) if matches!(error.reason, Some(Reason::CannotKeep { .. })) => {
            Err(Wrong::Applied(said(&error)))
        }
        Body::Error(error) => Err(Wrong::Said(said(&error))),
        Body::Ok(_) => Ok(()),
    }
}

/// The same source file the viewer shows, if it is still there.
///
/// # Errors
///
/// The folder when the source is missing or cannot be determined.
pub fn settings_file() -> Result<PathBuf, String> {
    let folder = no_folders().profiles()?;
    let mut client = connect().map_err(|e| e.to_string())?;
    let path = crate::viewer::menu_source(&folder, &mut client, None).map_err(|e| said(&e))?;
    path.map(|(file, _)| file)
        .filter(|file| file.is_file())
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
            sign::tell(app, &app.words.stays_off());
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
