//! Questions about the session. Nothing is changed.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
};
use windows_sys::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW, WTS_CURRENT_SESSION,
};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, GetUserObjectInformationW, OpenInputDesktop, UOI_NAME,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::{last_error, Handle};

/// `None`: Windows does not say.
pub fn is_locked() -> Option<bool> {
    const LOCKED: i32 = 0;
    const UNLOCKED: i32 = 1;
    let (mut info, mut size) = (null_mut(), 0);
    // SAFETY: Windows gives memory of the size it says, which is read once and
    // given back.
    let flags = unsafe {
        let this = WTS_CURRENT_SESSION;
        let done =
            WTSQuerySessionInformationW(null_mut(), this, WTSSessionInfoEx, &mut info, &mut size);
        if done == 0 || info.is_null() {
            return None;
        }
        let whole = size as usize >= size_of::<WTSINFOEXW>();
        let flags = whole.then(|| {
            let info = info.cast::<WTSINFOEXW>().read_unaligned();
            info.Data.WTSInfoExLevel1.SessionFlags
        });
        WTSFreeMemory(info.cast());
        flags
    };
    match flags? {
        LOCKED => Some(true),
        UNLOCKED => Some(false),
        _ => None,
    }
}

/// Whether keys go to the desktop with the windows. The lock screen and the
/// question for rights have one of their own, which keyrx may not even open.
pub fn desktop_is_there() -> bool {
    const READ_OBJECTS: u32 = 1;
    let mut name = [0u16; 64];
    // SAFETY: the buffer is as large as said; the desktop is closed once.
    unsafe {
        let desktop = OpenInputDesktop(0, 0, READ_OBJECTS);
        if desktop.is_null() {
            return false;
        }
        let size = u32::try_from(size_of_val(&name)).unwrap_or(0);
        let mut needed = 0;
        let into = name.as_mut_ptr().cast();
        let done = GetUserObjectInformationW(desktop, UOI_NAME, into, size, &mut needed);
        CloseDesktop(desktop);
        if done == 0 {
            return false;
        }
    }
    let name = name.split(|c| *c == 0).next().unwrap_or_default();
    String::from_utf16_lossy(name).eq_ignore_ascii_case("default")
}

/// Whether the window in front belongs to a program with more rights than this
/// one. Windows then hides its keys from keyrx.
pub fn front_is_elevated() -> bool {
    // SAFETY: only asks for numbers; the handle is closed by `Handle`.
    let theirs = unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut process);
        if process == 0 {
            return false;
        }
        let access = PROCESS_QUERY_LIMITED_INFORMATION;
        match Handle::new(OpenProcess(access, 0, process)) {
            Ok(process) => integrity(process.raw()),
            Err(_) => Err(last_error()),
        }
    };
    // SAFETY: this process, by a handle that needs no closing.
    let ours = integrity(unsafe { GetCurrentProcess() });
    match (theirs, ours) {
        (Ok(theirs), Ok(ours)) => theirs > ours,
        // It may not be asked: it has more rights.
        (Err(ERROR_ACCESS_DENIED), _) => true,
        _ => false,
    }
}

/// How much a process is trusted. The error is the number of Windows.
fn integrity(process: HANDLE) -> Result<u32, u32> {
    let mut buffer = [0u64; 16];
    // SAFETY: the buffer is as large as said and aligned for the structure;
    // the pointers inside point into it.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return Err(last_error());
        }
        let token = Handle::new(token).map_err(|_| last_error())?;
        let size = u32::try_from(size_of_val(&buffer)).unwrap_or(0);
        let (into, mut needed) = (buffer.as_mut_ptr(), 0);
        let what = TokenIntegrityLevel;
        if GetTokenInformation(token.raw(), what, into.cast(), size, &mut needed) == 0 {
            return Err(last_error());
        }
        let sid = (*into.cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let parts = u32::from(*GetSidSubAuthorityCount(sid));
        Ok(*GetSidSubAuthority(sid, parts.saturating_sub(1)))
    }
}
