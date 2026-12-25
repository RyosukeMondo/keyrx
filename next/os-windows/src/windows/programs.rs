//! Which programs that change keys run now. Reads names only; opens, ends and
//! changes no process.

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

use super::Handle;
use crate::remappers::{known, names};

/// By the names people know.
#[must_use]
pub fn remappers() -> Vec<String> {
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
            if known(&name).is_some() {
                found.push(name);
            }
            more = Process32NextW(all.raw(), &mut one);
        }
    }
    names(found.iter().map(String::as_str))
}
