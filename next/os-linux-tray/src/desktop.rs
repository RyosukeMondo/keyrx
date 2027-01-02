//! Other programs of the desktop, and this one once more.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A desktop without a program of its own for this runs the browser inside
/// `xdg-open`, which then stays. What has not failed until then may work.
const PATIENCE: Duration = Duration::from_secs(1);

fn start(mut program: Command) -> std::io::Result<Child> {
    program.stdin(Stdio::null()).stdout(Stdio::null());
    program.stderr(Stdio::null()).spawn()
}

/// A child that ended and that nobody asks about stays in the list of programs.
fn forget(mut child: Child) {
    std::thread::spawn(move || child.wait());
}

/// Shows an address or a folder with the program for it. `false`: none could.
pub fn show(what: impl AsRef<OsStr>) -> bool {
    let mut open = Command::new("xdg-open");
    open.arg(what);
    let Ok(mut open) = start(open) else {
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
    forget(open);
    true
}

/// The file of this program. After an upgrade the running one has none any more,
/// and the kernel says so behind the name: the new one is at the same place.
fn of(running: PathBuf) -> PathBuf {
    let text = running.to_str().and_then(|t| t.strip_suffix(" (deleted)"));
    text.map(PathBuf::from).unwrap_or(running)
}

/// This program once more, in a process of its own.
///
/// # Errors
///
/// When it does not start.
pub fn myself(arguments: &[&str]) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut again = Command::new(of(program));
    again.args(arguments);
    start(again).map(forget).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_an_upgrade_the_new_program_is_started() {
        for running in ["/usr/bin/keyrx-tray", "/usr/bin/keyrx-tray (deleted)"] {
            assert_eq!(of(running.into()), PathBuf::from("/usr/bin/keyrx-tray"));
        }
    }
}
