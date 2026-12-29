//! Which programs run now. Reads names and the class of one window only; opens,
//! ends and changes no process.

use std::ptr::null;

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

use super::Handle;
use crate::remappers::{known, names, SCRIPT_WINDOW};

/// The number and the file name of every process.
#[must_use]
pub fn running() -> Vec<(u32, String)> {
    let mut found = Vec::new();
    // SAFETY: the structure says its size; the handle is closed by `Handle`.
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return found;
        }
        let Ok(all) = Handle::new(all) else {
            return found;
        };
        let mut one: PROCESSENTRY32W = std::mem::zeroed();
        one.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all.raw(), &mut one);
        while more != 0 {
            let name = one.szExeFile.split(|c| *c == 0).next();
            let name = String::from_utf16_lossy(name.unwrap_or_default());
            found.push((one.th32ProcessID, name));
            more = Process32NextW(all.raw(), &mut one);
        }
    }
    found
}

/// Those that change keys, by the names people know.
#[must_use]
pub fn remappers() -> Vec<String> {
    let files = running().into_iter().map(|(_, file)| file);
    let mut found: Vec<String> = files.filter(|file| known(file).is_some()).collect();
    let (class, name) = SCRIPT_WINDOW;
    let class = super::wide(class);
    // SAFETY: the text ends with zero and lives until the call returns.
    if !unsafe { FindWindowW(class.as_ptr(), null()) }.is_null() {
        found.push(name.to_owned());
    }
    names(found.iter().map(String::as_str))
}
