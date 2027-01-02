//! Questions about the session and other programs. Nothing is changed, and no
//! permission is asked for.

use std::ffi::c_void;
use std::io::Result;
use std::time::{Duration, Instant};

use keyrx_engine::Micros;
use keyrx_host::in_front::{Eye, May, Seen};
use keyrx_host::protocol::Reason;
use keyrx_host::session::TellPresence;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::CGSessionCopyCurrentDictionary;

use super::ffi;
use crate::names::application;
use crate::sight::View;

/// Whether the user allows this program to change keys. It never asks them.
#[must_use]
pub fn is_allowed() -> bool {
    // SAFETY: only asks.
    unsafe { ffi::AXIsProcessTrusted() != 0 }
}

/// Explicit setup action only. macOS owns the prompt and the decision.
pub fn request_access() {
    if !is_allowed() {
        // SAFETY: ApplicationServices exports this constant for the lifetime of
        // the process. The dictionary retains both CF objects during the call.
        unsafe {
            let options = CFDictionary::from_slices(
                &[ffi::kAXTrustedCheckOptionPrompt],
                &[CFBoolean::new(true)],
            );
            ffi::AXIsProcessTrustedWithOptions(&options);
        }
    }
}

struct Session(CFRetained<CFDictionary<CFString, CFType>>);

impl Session {
    /// `None`: this process belongs to no session with a screen.
    fn now() -> Option<Self> {
        let session = CGSessionCopyCurrentDictionary()?;
        // SAFETY: the keys are texts (`CGSession.h`); values are checked.
        Some(Self(unsafe { CFRetained::cast_unchecked(session) }))
    }

    fn value(&self, key: &'static str) -> Option<CFRetained<CFType>> {
        self.0.get(&CFString::from_static_str(key))
    }

    /// Some of them are numbers, others truth values.
    fn is(&self, key: &'static str) -> bool {
        let Some(value) = self.value(key) else {
            return false;
        };
        match value.downcast::<CFBoolean>() {
            Ok(value) => value.as_bool(),
            Err(value) => value
                .downcast::<CFNumber>()
                .is_ok_and(|n| n.as_i64() != Some(0)),
        }
    }
}

/// Everything but the tap and the lamp, which the caller knows.
#[must_use]
pub fn view() -> View {
    let session = Session::now();
    let is = |key| session.as_ref().is_some_and(|s| s.is(key));
    // SAFETY: only asks.
    let secure_input = unsafe { ffi::IsSecureEventInputEnabled() != 0 };
    let secure_by = session.as_ref().filter(|_| secure_input).and_then(|s| {
        let pid = s.value("kCGSSessionSecureInputPID")?;
        let pid = pid.downcast::<CFNumber>().ok()?.as_i32()?;
        file_of(pid).map(|file| application(&file).to_owned())
    });
    View {
        allowed: is_allowed(),
        tap_works: true,
        secure_input,
        secure_by,
        locked: is("CGSSessionScreenIsLocked"),
        away: !is("kCGSSessionOnConsoleKey"),
        slept: slept(),
        caps_lock: false,
    }
}

/// How long the computer has slept since it started: one clock goes on then
/// and the other does not (`clock_gettime(3)`).
fn slept() -> Micros {
    let read = |clock| {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: writes one time.
        unsafe { libc::clock_gettime(clock, &raw mut time) };
        let time = time.tv_sec * 1_000_000 + time.tv_nsec / 1_000;
        Micros::try_from(time).unwrap_or(0)
    };
    let awake = read(libc::CLOCK_UPTIME_RAW);
    read(libc::CLOCK_MONOTONIC_RAW).saturating_sub(awake)
}

/// The file of a program, if it runs.
#[must_use]
pub fn file_of(pid: i32) -> Option<String> {
    let mut buffer = [0u8; 4096];
    let size = u32::try_from(buffer.len()).unwrap_or(0);
    // SAFETY: the buffer is as large as said.
    let length = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), size) };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    let file = buffer.get(..length)?;
    Some(String::from_utf8_lossy(file).into_owned())
}

/// Who started a program; `None` if that one is gone.
#[must_use]
pub fn parent(pid: i32) -> Option<i32> {
    // SAFETY: the structure is plain numbers and as large as said.
    let info = unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let size = i32::try_from(size_of_val(&info)).unwrap_or(0);
        let into = (&raw mut info).cast::<c_void>();
        let read = libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, into, size);
        (read == size).then_some(info)
    };
    let parent = i32::try_from(info?.pbi_ppid).ok()?;
    // 1 takes over whoever lost its parent, and starts applications.
    (parent > 1).then_some(parent)
}

/// The files of all programs that this user may ask for.
#[must_use]
pub fn programs() -> Vec<String> {
    let mut pids = vec![0i32; 8_192];
    let size = i32::try_from(size_of_val(&pids[..])).unwrap_or(0);
    // SAFETY: the buffer is as large as said.
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) };
    pids.truncate(usize::try_from(count).unwrap_or(0));
    pids.into_iter().filter_map(file_of).collect()
}

/// Asks macOS again and again: it tells such things only to programs with a
/// window.
pub fn watch_session(tell: TellPresence) {
    const EVERY: Duration = Duration::from_millis(500);
    let run = move || {
        let mut before = None;
        loop {
            let now = view().presence();
            if before != Some(now) && !tell(now) {
                return;
            }
            before = Some(now);
            std::thread::sleep(EVERY);
        }
    };
    // Without it the host knows nothing and refuses to record.
    let _ = std::thread::Builder::new().spawn(run);
}

/// The program in front; `None`: macOS does not say.
#[must_use]
pub fn in_front() -> Option<String> {
    let (mut psn, mut pid) = (ffi::Psn::default(), 0);
    // SAFETY: both only write into what they are given.
    let known = unsafe {
        ffi::GetFrontProcess(&raw mut psn) == 0
            && ffi::GetProcessPID(&raw const psn, &raw mut pid) == 0
    };
    let file = file_of(pid).filter(|_| known)?;
    Some(application(&file).to_owned())
}

struct Front(Option<String>);

/// # Errors
///
/// None; the desktop is always there.
pub fn open_eye(_: May) -> std::result::Result<Box<dyn Eye>, Reason> {
    Ok(Box::new(Front(None)))
}

impl Eye for Front {
    fn look(&mut self, within: Duration) -> Result<Seen> {
        const EVERY: Duration = Duration::from_millis(100);
        let end = Instant::now() + within;
        loop {
            let now = in_front();
            let left = end.saturating_duration_since(Instant::now());
            if now != self.0 || left.is_zero() {
                self.0.clone_from(&now);
                let why = || {
                    Seen::Unknown(Reason::other(
                        "macOS does not say which program is in front",
                    ))
                };
                return Ok(now.map_or_else(why, Seen::Program));
            }
            std::thread::sleep(EVERY.min(left));
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn this_program_knows_itself_and_who_started_it() {
        let me = i32::try_from(std::process::id()).unwrap();
        let file = std::env::current_exe().unwrap();
        let said = file_of(me).unwrap();
        assert_eq!(
            std::fs::canonicalize(said).unwrap(),
            file.canonicalize().unwrap()
        );
        assert_eq!(
            parent(me),
            Some(i32::try_from(std::os::unix::process::parent_id()).unwrap())
        );
        assert_eq!(file_of(i32::MAX), None);
        assert!(programs().len() > 1);
    }

    /// Sleep adds up; the clocks alone are not a sleep.
    #[test]
    fn a_computer_that_is_awake_does_not_sleep() {
        let before = view();
        std::thread::sleep(Duration::from_millis(50));
        assert!(!view().lost_sight_since(&before));
    }
}
