//! Questions about the session. Nothing is changed.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenElevationType,
    TokenElevationTypeFull, TokenIntegrityLevel, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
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
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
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
    let Some(theirs) = trust_in_front() else {
        return false;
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

/// `None`: no window is in front, or it has no layout.
pub fn layout_in_front_is_japanese() -> Option<bool> {
    const LANGUAGE: usize = 0x3FF;
    const JAPANESE: usize = 0x11;
    // SAFETY: only asks for numbers.
    let layout = unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), null_mut());
        (thread != 0).then(|| GetKeyboardLayout(thread))
    };
    let layout = layout.map(|layout| layout as usize);
    layout
        .filter(|layout| *layout != 0)
        .map(|layout| layout & LANGUAGE == JAPANESE)
}

/// How much the program in front is trusted, or the number of the error.
/// `None`: no window is in front.
pub fn trust_in_front() -> Option<Result<u32, u32>> {
    // SAFETY: only asks for numbers; the handle is closed by `Handle`.
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut process);
        if process == 0 {
            return None;
        }
        let access = PROCESS_QUERY_LIMITED_INFORMATION;
        Some(match Handle::new(OpenProcess(access, 0, process)) {
            Ok(process) => integrity(process.raw()),
            Err(_) => Err(last_error()),
        })
    }
}

/// Whether this process has more rights than the other programs of the user,
/// because somebody started it "as administrator".
pub fn is_raised() -> bool {
    let mut kind = 0;
    // SAFETY: the number is as large as said; the token is closed by `Handle`.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let Ok(token) = Handle::new(token) else {
            return false;
        };
        let (into, mut needed) = ((&raw mut kind).cast(), 0);
        let size = size_of_val(&kind) as u32;
        let done = GetTokenInformation(token.raw(), TokenElevationType, into, size, &mut needed);
        done != 0 && kind == TokenElevationTypeFull
    }
}

/// Whether this program has the rights to end `process`, which has as much trust
/// at most.
pub fn may_end(process: u32) -> bool {
    // SAFETY: only asks for numbers; the handle is closed by `Handle`.
    unsafe {
        let access = PROCESS_QUERY_LIMITED_INFORMATION;
        let Ok(theirs) = Handle::new(OpenProcess(access, 0, process)) else {
            return false;
        };
        let ours = integrity(GetCurrentProcess());
        matches!((integrity(theirs.raw()), ours), (Ok(theirs), Ok(ours)) if theirs <= ours)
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
