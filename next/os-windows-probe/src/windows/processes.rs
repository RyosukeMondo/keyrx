//! Which programs that change keys run now. Reads names only; opens, ends and
//! changes no process.

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

use crate::remappers::known;

/// The names to show, each once. All other names are dropped here.
pub fn remappers() -> Vec<&'static str> {
    let mut found = Vec::new();
    // SAFETY: the structure says its size; the handle is closed here.
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return found;
        }
        let mut one: PROCESSENTRY32W = std::mem::zeroed();
        one.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all, &mut one);
        while more != 0 {
            let name = one.szExeFile.split(|c| *c == 0).next();
            let name = String::from_utf16_lossy(name.unwrap_or_default());
            if let Some(name) = known(&name).filter(|n| !found.contains(n)) {
                found.push(name);
            }
            more = Process32NextW(all, &mut one);
        }
        CloseHandle(all);
    }
    found
}
