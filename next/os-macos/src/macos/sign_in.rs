//! The start at sign-in: one file for `launchd` in the home of this user. It
//! shows in the System Settings under "Login Items & Extensions", where the
//! user can switch it off, too.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const NAME: &str = "local.keyrx.service";

/// Whether keyrx starts at sign-in; with `on` it changes that first, for the
/// next one.
///
/// # Errors
///
/// When the file cannot be written.
pub fn at_sign_in(on: Option<bool>) -> Result<bool, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let this = std::env::current_exe().map_err(|e| e.to_string())?;
    at_sign_in_of(Path::new(&home), &this, on)
}

fn at_sign_in_of(home: &Path, program: &Path, on: Option<bool>) -> Result<bool, String> {
    let file = file(home);
    let failed = |e: std::io::Error| format!("{}: {e}", file.display());
    match on {
        Some(true) => {
            let program = program.to_str().ok_or("the program has a strange name")?;
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder).map_err(failed)?;
            }
            std::fs::write(&file, plist(program)).map_err(failed)?;
        }
        Some(false) => match std::fs::remove_file(&file) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(failed(e)),
            _ => {}
        },
        None => {}
    }
    Ok(file.is_file())
}

fn file(home: &Path) -> PathBuf {
    let folder = home.join("Library/LaunchAgents");
    folder.join(NAME).with_extension("service.plist")
}

/// The watchdog starts a worker again by itself, so `launchd` does not have to.
/// `Interactive`: else macOS makes it slow, as a program in the background.
fn plist(program: &str) -> String {
    let program = program.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{NAME}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{program}</string>
        <string>run</string>
        <string>--all-keyboards</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>LimitLoadToSessionType</key>
    <string>Aqua</string>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn it_is_one_file_that_macos_can_read() {
        let home = tempfile::tempdir().unwrap();
        let program = Path::new("/Applications/a & b/keyrx");
        let ask = |on| at_sign_in_of(home.path(), program, on).unwrap();
        assert_eq!([ask(None), ask(Some(true)), ask(None)], [false, true, true]);
        let mut check = std::process::Command::new("/usr/bin/plutil");
        let read = check.args(["-extract", "ProgramArguments.0", "raw", "-o", "-"]);
        let read = read.arg(file(home.path())).output().unwrap();
        assert_eq!(read.stdout.trim_ascii(), b"/Applications/a & b/keyrx");
        assert_eq!([ask(Some(false)), ask(Some(false))], [false, false]);
    }
}
