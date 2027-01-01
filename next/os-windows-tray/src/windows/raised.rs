//! The copy of keyrx that has the rights of an administrator, so that the keys
//! also work in windows of an administrator.
//!
//! It lies in "Program Files", where no ordinary program can change it, and a
//! task of the Task Scheduler starts it. Windows asks the user once, when this is
//! switched on; nothing here goes around that question.

use std::io::{Error, Result};
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;

use keyrx_host::platform::Platform as _;
use keyrx_os_windows::windows::user::me;
use keyrx_os_windows::windows::{look, program_files, wide, Pc};
use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use super::{mark, set_at_sign_in, sign, start, yamy, AT_SIGN_IN};
use crate::task::{xml, NAME};
use crate::words::Words;

const PROGRAMS: [&str; 3] = ["keyrx-tray.exe", "keyrx-background.exe", "keyrx.exe"];
const SIGN: &str = PROGRAMS[0];

fn tasks(arguments: &[&str]) -> Result<bool> {
    let mut command = Command::new(start::of_windows("schtasks.exe"));
    let command = command.args(arguments).creation_flags(CREATE_NO_WINDOW);
    Ok(command.output()?.status.success())
}

/// Whether the task is there.
pub fn is_set_up() -> bool {
    tasks(&["/query", "/tn", NAME]).unwrap_or(false)
}

fn folder() -> Result<PathBuf> {
    Ok(program_files()?.join("keyrx"))
}

fn ours() -> Result<PathBuf> {
    let this = std::env::current_exe()?;
    let folder = this.parent().map(Path::to_path_buf);
    folder.ok_or_else(|| Error::other("this program does not find itself"))
}

/// Whether both copies are of the same version.
fn is_same() -> Result<bool> {
    let (ours, theirs) = (ours()?, folder()?);
    for name in PROGRAMS {
        let theirs = std::fs::read(theirs.join(name)).unwrap_or_default();
        if std::fs::read(ours.join(name))? != theirs {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Starts the copy with the rights. After an update it is first renewed, which
/// Windows asks the user about.
pub fn start(words: Words) {
    let done = if is_same().unwrap_or(true) {
        tasks(&["/run", "/tn", NAME]).unwrap_or(false)
    } else {
        ask_for_change(true, false) == Some(true)
    };
    if !done {
        start::say(words, words.failed());
    }
}

/// Runs this program with the rights of an administrator and waits for it.
/// `None`: the user said no.
pub fn ask_for(arguments: &[&str]) -> Option<bool> {
    let this = std::env::current_exe().ok()?;
    start::raised(this.as_os_str(), &arguments.join(" "), None, true)
}

fn ask_for_change(on: bool, end_yamy: bool) -> Option<bool> {
    let user = me().ok()?.user;
    let mut arguments = vec!["--raise", if on { "on" } else { "off" }, &user];
    arguments.extend(end_yamy.then_some("--end-yamy"));
    ask_for(&arguments)
}

/// From the menu. The other process ends this sign when it is ready.
pub fn change_by_asking(words: Words, end_yamy: bool) {
    if ask_for_change(true, end_yamy) != Some(true) && end_yamy {
        start::say(words, words.yamy_stays());
    }
}

/// For the uninstaller.
pub fn lower_by_asking() -> bool {
    !is_set_up() || ask_for_change(false, false) == Some(true)
}

/// Runs with the rights. `user` asked for it, and only for themselves.
pub fn change(on: bool, user: &str, end_yamy: bool, words: Words) -> bool {
    let changed = if !look::is_raised() || me().map_or(true, |me| me.user != user) {
        Err(Error::other(words.pick(
            "the permission was given by another user",
            "別のユーザーの許可では設定できません",
        )))
    } else if on {
        raise(user, end_yamy)
    } else {
        lower(user)
    };
    if let Err(why) = &changed {
        start::say(words, &format!("{}\n\n{why}", words.failed()));
    }
    changed.is_ok()
}

fn raise(user: &str, end_yamy: bool) -> Result<()> {
    let refreshing = is_set_up();
    let (from, to) = (ours()?, folder()?);
    std::fs::create_dir_all(&to)?;
    // The one that runs has these files, or will be replaced by them.
    sign::end_running();
    for name in PROGRAMS {
        std::fs::copy(from.join(name), to.join(name))?;
    }
    let task = to.join("task.xml");
    let program = to.join(SIGN);
    let text = xml(user, &program.display().to_string(), AT_SIGN_IN);
    let bytes: Vec<u8> = [0xFEFF]
        .into_iter()
        .chain(text.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    std::fs::write(&task, bytes)?;
    let place = task.display().to_string();
    let made = tasks(&["/create", "/f", "/tn", NAME, "/xml", &place])?;
    let _ = std::fs::remove_file(&task);
    if !made {
        return Err(Error::other("the Task Scheduler refused the task"));
    }
    // Now the task starts it, and not the list of the user.
    Pc.at_sign_in(Some(false)).map_err(Error::other)?;
    if !refreshing {
        super::mark(mark::NOT_AT_SIGN_IN, false);
    }
    if end_yamy {
        yamy::end();
    }
    super::mark(mark::BY_HAND, true);
    tasks(&["/run", "/tn", NAME])?;
    Ok(())
}

fn lower(_: &str) -> Result<()> {
    sign::end_running();
    if is_set_up() && !tasks(&["/delete", "/f", "/tn", NAME])? {
        return Err(Error::other(
            "the Task Scheduler refused to remove the task",
        ));
    }
    let folder = folder()?;
    for name in PROGRAMS {
        delete(&folder.join(name));
    }
    let _ = std::fs::remove_dir(&folder);
    Ok(())
}

/// At once, or if it runs when the computer starts next.
fn delete(file: &Path) {
    if std::fs::remove_file(file).is_err() && file.exists() {
        let file = wide(&file.display().to_string());
        // SAFETY: the text ends with zero and lives until the call returns.
        unsafe { MoveFileExW(file.as_ptr(), null_mut(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    }
}

/// From the menu of the copy with the rights: it goes, and the ordinary one comes.
/// It runs none of the files that ordinary programs can change.
pub fn lower_this() {
    let was_at_sign_in = super::is_at_sign_in();
    let _ = tasks(&["/delete", "/f", "/tn", NAME]);
    super::mark(mark::NOT_AT_SIGN_IN, false);
    if let Some(app) = super::APP.get() {
        app.leave();
    }
    let programs = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let ordinary = programs.map(|p| p.join("Programs").join("keyrx").join(SIGN));
    // It waits until this one is gone.
    let arguments = if was_at_sign_in {
        "--after --set-at-sign-in"
    } else {
        "--after"
    };
    if let Some(ordinary) = ordinary.filter(|program| program.is_file()) {
        start::ordinary(&ordinary, arguments);
    }
    if let Ok(folder) = folder() {
        for name in PROGRAMS {
            delete(&folder.join(name));
        }
        delete(&folder);
    }
    sign::go();
}

/// Started by [`lower_this`].
pub fn follows(arguments: &[&str]) {
    if arguments.contains(&"--after") {
        sign::wait_for_running();
    }
    if arguments.contains(&"--set-at-sign-in") {
        let _ = set_at_sign_in(true);
    }
}
