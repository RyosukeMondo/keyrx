//! yamy, which gave the keys their meaning before. It is only ended when the user
//! says so, and can be started again; none of its files is touched.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null;
use std::time::{Duration, Instant};

use keyrx_os_windows::windows::look::{is_raised, may_end};
use keyrx_os_windows::windows::programs::running;
use keyrx_os_windows::windows::{wide, Handle};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_COMMAND};

use super::{in_state, start};

/// The file name of the program that was ended, and whether it had the rights of
/// an administrator.
const MEMORY: &str = "yamy.txt";
/// The window behind its sign, and what its menu sends for "Exit": the same in
/// every version since 2008.
const WINDOW: &str = "mayuTasktray";
const EXIT: usize = 40001;

fn is_yamy(file: &str) -> bool {
    let file = file.to_lowercase();
    ["yamy.exe", "yamy32.exe", "yamy64.exe"].contains(&file.as_str())
}

/// Helps yamy with programs of 32 bits, and stays when yamy is killed.
fn is_helper(file: &str) -> bool {
    file.to_lowercase().starts_with("yamyd")
}

fn all(is: fn(&str) -> bool) -> Vec<u32> {
    let all = running().into_iter();
    all.filter(|(_, file)| is(file)).map(|(id, _)| id).collect()
}

/// Whether it has more rights than this program, which then cannot end it.
pub fn is_out_of_reach() -> bool {
    all(is_yamy).into_iter().any(|id| !may_end(id))
}

fn path(process: u32) -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffer is as large as said; the handle is closed by `Handle`.
    unsafe {
        let access = PROCESS_QUERY_LIMITED_INFORMATION;
        let process = Handle::new(OpenProcess(access, 0, process)).ok()?;
        let into = path.as_mut_ptr();
        QueryFullProcessImageNameW(process.raw(), PROCESS_NAME_WIN32, into, &mut length);
    }
    let path = String::from_utf16_lossy(path.get(..length as usize)?);
    (!path.is_empty()).then(|| path.into())
}

/// Writes down which yamy runs, for the way back.
pub fn remember() {
    let Some(process) = all(is_yamy).first().copied() else {
        return;
    };
    let (Some(path), Some(memory)) = (path(process), in_state(MEMORY)) else {
        return;
    };
    let rights = if may_end(process) && !is_raised() {
        "ordinary"
    } else {
        "raised"
    };
    // Without it there is no entry for the way back, and yamy starts as always.
    let _ = std::fs::write(memory, format!("{rights}\n{}\n", path.display()));
}

/// The program, and whether it had the rights of an administrator.
fn remembered() -> Option<(PathBuf, bool)> {
    let text = std::fs::read_to_string(in_state(MEMORY)?).ok()?;
    let (rights, path) = text.trim_end().split_once('\n')?;
    let path = PathBuf::from(path);
    let is_it = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(is_yamy);
    (is_it && path.is_file()).then_some((path, rights == "raised"))
}

pub fn can_come_back() -> bool {
    remembered().is_some() && all(is_yamy).is_empty()
}

/// Ends yamy the way its own menu does, and by force only if it does not go.
/// Whether it is gone.
pub fn end() -> bool {
    const PATIENCE: Duration = Duration::from_secs(4);
    let class = wide(WINDOW);
    // SAFETY: the text ends with zero and lives until the call returns.
    unsafe {
        let window = FindWindowW(class.as_ptr(), null());
        if !window.is_null() {
            PostMessageW(window, WM_COMMAND, EXIT, 0);
        }
    }
    let is_gone = || all(is_yamy).is_empty() && all(is_helper).is_empty();
    let asked = Instant::now();
    while !is_gone() && asked.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(50));
    }
    for process in all(is_yamy).into_iter().chain(all(is_helper)) {
        // SAFETY: the handle is closed by `Handle`.
        unsafe {
            let access = PROCESS_TERMINATE | SYNCHRONIZE;
            if let Ok(process) = Handle::new(OpenProcess(access, 0, process)) {
                TerminateProcess(process.raw(), 1);
                WaitForSingleObject(process.raw(), 2000);
            }
        }
    }
    is_gone()
}

/// Starts the yamy that was ended, with the rights it had. With those of an
/// administrator Windows asks the user first.
pub fn start() -> bool {
    let Some((program, was_raised)) = remembered() else {
        return false;
    };
    let folder = program.parent().unwrap_or(Path::new(""));
    if was_raised {
        return start::raised(program.as_os_str(), "", Some(folder), false).is_some();
    }
    Command::new(&program).current_dir(folder).spawn().is_ok()
}

/// The same from any program of ours. One that has more rights does not start
/// yamy itself: any program of the user could have written down another file.
pub fn start_as_before() {
    if !is_raised() {
        start();
    } else if let Ok(this) = std::env::current_exe() {
        start::ordinary(&this, "--start-yamy");
    }
}
