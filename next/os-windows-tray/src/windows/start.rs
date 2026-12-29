//! Other programs, questions to the user, and this program itself.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use std::ptr::{null, null_mut};

use keyrx_os_windows::windows::look::is_raised;
use keyrx_os_windows::windows::{last_error, wide, Handle};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, WAIT_OBJECT_0};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Security::{
    DuplicateTokenEx, SecurityImpersonation, TokenPrimary, TOKEN_ADJUST_DEFAULT,
    TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY,
};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, CreateProcessWithTokenW, GetExitCodeProcess, OpenProcess, OpenProcessToken,
    WaitForSingleObject, INFINITE, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    STARTUPINFOW,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetShellWindow, GetWindowThreadProcessId, MessageBoxW, IDYES, MB_ICONINFORMATION,
    MB_ICONQUESTION, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, SW_SHOWNORMAL,
};

use crate::words::Words;

pub fn is_japanese() -> bool {
    const LANGUAGE: u16 = 0x3FF;
    const JAPANESE: u16 = 0x11;
    // SAFETY: only asks for a number.
    unsafe { GetUserDefaultUILanguage() & LANGUAGE == JAPANESE }
}

/// `None`: this program runs already in this session.
pub fn only_one() -> Option<Handle> {
    let name = wide(r"Local\keyrx-tray");
    // SAFETY: the name ends with zero and lives until the call returns.
    let made = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    let there = last_error() == ERROR_ALREADY_EXISTS;
    // One with more rights has it: then it may not even be opened.
    Handle::new(made).ok().filter(|_| !there)
}

fn message(words: Words, text: &str, kind: u32) -> i32 {
    let (text, title) = (wide(text), wide(words.pick("keyrx", "keyrx")));
    let kind = kind | MB_SETFOREGROUND | MB_TOPMOST;
    // SAFETY: the texts end with zero and live until the call returns.
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), kind) }
}

pub fn say(words: Words, text: &str) {
    message(words, text, MB_OK | MB_ICONINFORMATION);
}

/// Yes or no.
pub fn ask(words: Words, question: &str) -> bool {
    message(words, question, MB_YESNO | MB_ICONQUESTION) == IDYES
}

/// Starts `program` with the rights of an administrator: Windows asks the user.
/// Waits for its end if asked to. `None`: the user said no, or it did not
/// start; else whether it ended well.
pub fn raised(program: &OsStr, arguments: &str, folder: Option<&Path>, wait: bool) -> Option<bool> {
    let zero = |text: &OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, program, arguments) = (wide("runas"), zero(program), wide(arguments));
    let folder = folder.map(|folder| zero(folder.as_os_str()));
    // SAFETY: the structure says its size; the texts end with zero and live until
    // the call returns; the process is closed by `Handle`.
    unsafe {
        let how = (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).cast_unsigned();
        CoInitializeEx(null(), how);
        let mut what: SHELLEXECUTEINFOW = std::mem::zeroed();
        what.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        what.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        what.lpVerb = verb.as_ptr();
        what.lpFile = program.as_ptr();
        what.lpParameters = arguments.as_ptr();
        what.lpDirectory = folder.as_ref().map_or(null(), |folder| folder.as_ptr());
        what.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut what) == 0 {
            return None;
        }
        let process = Handle::new(what.hProcess).ok()?;
        if !wait {
            return Some(true);
        }
        let mut code = 1;
        let ended = WaitForSingleObject(process.raw(), INFINITE) == WAIT_OBJECT_0;
        GetExitCodeProcess(process.raw(), &mut code);
        Some(ended && code == 0)
    }
}

/// Starts a program with the ordinary rights of the user, also when this one has
/// more: it gets those of the desktop.
pub fn ordinary(program: &Path, arguments: &str) -> bool {
    let line = format!("\"{}\" {arguments}", program.display());
    if !is_raised() {
        use std::os::windows::process::CommandExt as _;
        let mut command = std::process::Command::new(program);
        return command.raw_arg(arguments).spawn().is_ok();
    }
    let mut line = wide(&line);
    // SAFETY: the structures say their size; every handle is closed by `Handle`.
    unsafe {
        let mut desktop = 0;
        GetWindowThreadProcessId(GetShellWindow(), &mut desktop);
        let access = PROCESS_QUERY_LIMITED_INFORMATION;
        let Ok(desktop) = Handle::new(OpenProcess(access, 0, desktop)) else {
            return false;
        };
        let (mut token, mut copy) = (null_mut(), null_mut());
        if OpenProcessToken(desktop.raw(), TOKEN_DUPLICATE | TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let Ok(token) = Handle::new(token) else {
            return false;
        };
        let access = TOKEN_QUERY
            | TOKEN_DUPLICATE
            | TOKEN_ASSIGN_PRIMARY
            | TOKEN_ADJUST_DEFAULT
            | TOKEN_ADJUST_SESSIONID;
        let (level, kind) = (SecurityImpersonation, TokenPrimary);
        if DuplicateTokenEx(token.raw(), access, null(), level, kind, &mut copy) == 0 {
            return false;
        }
        let Ok(copy) = Handle::new(copy) else {
            return false;
        };
        let mut start: STARTUPINFOW = std::mem::zeroed();
        start.cb = size_of::<STARTUPINFOW>() as u32;
        let mut made: PROCESS_INFORMATION = std::mem::zeroed();
        let (into, environment) = (line.as_mut_ptr(), null());
        let done = CreateProcessWithTokenW(
            copy.raw(),
            0,
            null(),
            into,
            0,
            environment,
            null(),
            &start,
            &mut made,
        );
        let _ = (Handle::new(made.hProcess), Handle::new(made.hThread));
        done != 0
    }
}

/// A program of Windows, by its place and not by a search.
pub fn of_windows(name: &str) -> std::path::PathBuf {
    let folder = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    Path::new(&folder).join("System32").join(name)
}

/// Opens a settings file for the user.
pub fn edit(file: &Path) {
    ordinary(
        &of_windows("notepad.exe"),
        &format!("\"{}\"", file.display()),
    );
}
