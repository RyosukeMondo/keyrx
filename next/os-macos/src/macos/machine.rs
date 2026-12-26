//! The [`Machine`] that is really there.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use keyrx_engine::Micros;
use keyrx_host::os::{OsError, Waker};
use objc2_app_kit::NSEvent;
use objc2_core_graphics::{CGEvent, CGEventSource, CGEventSourceStateID, CGEventTapLocation};

use super::tap::Tap;
use super::{event, ffi, hid, look, now};
use crate::front::Front;
use crate::keys::{Meaning, Place, CAPS_LOCK};
use crate::machine::{Codes, Machine, Press};
use crate::roster::Plugged;
use crate::sight::View;

/// Wakes the loop.
#[derive(Default)]
struct Bell {
    rung: Mutex<bool>,
    heard: Condvar,
}

impl Bell {
    fn ring(&self) {
        *self.rung.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.heard.notify_one();
    }

    fn wait(&self, most: Duration) {
        let rung = self.rung.lock().unwrap_or_else(PoisonError::into_inner);
        let waited = self.heard.wait_timeout_while(rung, most, |rung| !*rung);
        let (mut rung, _) = waited.unwrap_or_else(PoisonError::into_inner);
        *rung = false;
    }
}

pub struct Real {
    bell: Arc<Bell>,
    tap: Tap,
    lamp: Lamp,
    only_one: Option<File>,
}

impl Real {
    /// Listens to no key yet.
    ///
    /// # Errors
    ///
    /// When macOS gives no thread.
    pub fn open(front: &Arc<Front>) -> Result<Self, OsError> {
        super::prepare::hurry();
        let bell = Arc::new(Bell::default());
        let tap = Tap::start(Arc::clone(front), waker(&bell))?;
        Ok(Self {
            bell,
            tap,
            lamp: Lamp::open(),
            only_one: None,
        })
    }
}

fn waker(bell: &Arc<Bell>) -> Waker {
    let bell = Arc::clone(bell);
    Arc::new(move || bell.ring())
}

/// Sends in this order. The watchdog uses it, too.
pub fn send(presses: &[Press]) {
    // Without the permission macOS might ask the user for it.
    if !look::is_allowed() {
        return;
    }
    let source = event::source();
    for press in presses {
        if let Some(event) = event::write(press, source.as_deref()) {
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        }
    }
}

/// `CapsLock`, as the part of macOS that switches its lamp knows it.
struct Lamp(u32);

impl Lamp {
    fn open() -> Self {
        let mut connect = 0;
        // SAFETY: the dictionary is given away to the call; the service is
        // given back once.
        unsafe {
            let matching = ffi::IOServiceMatching(c"IOHIDSystem".as_ptr());
            let service = ffi::IOServiceGetMatchingService(0, matching);
            if service != 0 {
                let this = ffi::THIS_TASK;
                ffi::IOServiceOpen(service, this, ffi::PARAM_CONNECT, &raw mut connect);
                ffi::IOObjectRelease(service);
            }
        }
        Self(connect)
    }

    fn is_on(&self) -> bool {
        let mut on = false;
        // SAFETY: writes one truth value.
        unsafe { ffi::IOHIDGetModifierLockState(self.0, ffi::CAPS_LOCK_STATE, &raw mut on) };
        on
    }

    fn switch(&self) -> bool {
        // SAFETY: plain numbers.
        unsafe { ffi::IOHIDSetModifierLockState(self.0, ffi::CAPS_LOCK_STATE, !self.is_on()) };
        self.is_on()
    }
}

/// A folder of this user only, the same for every program.
fn temporary_folder() -> Option<PathBuf> {
    let mut buffer = [0u8; 1024];
    // SAFETY: the buffer is as large as said.
    let length = unsafe {
        let into = buffer.as_mut_ptr().cast();
        libc::confstr(libc::_CS_DARWIN_USER_TEMP_DIR, into, buffer.len())
    };
    let folder = buffer.get(..length.checked_sub(1)?)?;
    std::str::from_utf8(folder).ok().map(PathBuf::from)
}

/// `None`: another one has it.
fn lock(file: &std::path::Path) -> std::io::Result<Option<File>> {
    let mut options = OpenOptions::new();
    let options = options.create(true).truncate(false).write(true);
    std::os::unix::fs::OpenOptionsExt::custom_flags(options, libc::O_NOFOLLOW);
    let file = options.open(file)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// `None`: another keyrx of this user has the keyboards.
fn only_one() -> Result<Option<File>, OsError> {
    let folder = temporary_folder().ok_or_else(|| OsError("macOS gives no folder".into()))?;
    lock(&folder.join("keyrx-next.lock")).map_err(|e| OsError(e.to_string()))
}

/// Gives back what a worker had borrowed that is gone. If another keyrx has the
/// keyboards, what is borrowed is its own.
pub fn give_back() {
    if let Ok(Some(_only_one)) = only_one() {
        drop(hid::keyboards(&Codes::Own));
    }
}

impl Machine for Real {
    fn now(&self) -> Micros {
        now()
    }

    fn waker(&self) -> Waker {
        waker(&self.bell)
    }

    fn sleep(&mut self, until: Option<Micros>) {
        /// Nothing is due; it asks again all the same.
        const LONG: Duration = Duration::from_secs(3_600);
        let left = until.map(|until| Duration::from_micros(until.saturating_sub(now())));
        if left != Some(Duration::ZERO) {
            self.bell.wait(left.unwrap_or(LONG).min(LONG));
        }
    }

    fn tap(&mut self, on: bool) -> Result<(), OsError> {
        self.tap.set(on)
    }

    fn look(&mut self) -> View {
        View {
            tap_works: self.tap.works(),
            caps_lock: self.lamp.is_on(),
            ..look::view()
        }
    }

    fn keyboards(&mut self, codes: &Codes) -> Vec<Plugged> {
        hid::keyboards(codes)
    }

    fn send(&mut self, presses: &[Press]) {
        send(presses);
    }

    fn switch_caps_lock(&mut self) -> bool {
        self.lamp.switch()
    }

    fn down(&self) -> Vec<Place> {
        let is_down = |code: &u16| {
            let keyboards = CGEventSourceStateID::HIDSystemState;
            CGEventSource::key_state(keyboards, *code) && *code != CAPS_LOCK.0
        };
        let place = |code| Place::of_code(code, Meaning::default());
        (0..0x80).filter(is_down).map(place).collect()
    }

    fn repeats(&self) -> (Micros, Micros) {
        let micros = |seconds: f64| Duration::try_from_secs_f64(seconds);
        let micros = |seconds| {
            let time = micros(seconds).unwrap_or(Duration::MAX).as_micros();
            // Somebody who switched repeats off gets none.
            Micros::try_from(time).unwrap_or(Micros::MAX)
        };
        (
            micros(NSEvent::keyRepeatDelay()),
            micros(NSEvent::keyRepeatInterval()),
        )
    }

    fn claim(&mut self) -> Result<bool, OsError> {
        // One that starts asks for a moment only, to give back what was left.
        for _ in 0..10 {
            if self.only_one.is_some() {
                break;
            }
            self.only_one = only_one()?;
            if self.only_one.is_none() {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        Ok(self.only_one.is_some())
    }

    fn unclaim(&mut self) {
        self.only_one = None;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::time::Instant;

    /// Asks only: no tap, no key, no lamp.
    #[test]
    fn questions_to_this_mac_have_answers() {
        let mut real = Real::open(&Arc::new(Front::default())).unwrap();
        let view = real.look();
        assert!(view.tap_works && !real.keyboards_are_borrowed());
        assert_eq!(real.lamp.is_on(), view.caps_lock);
        let (delay, interval) = real.repeats();
        assert!(delay > 50_000 && interval > 5_000, "{delay} {interval}");
        real.down();
    }

    impl Real {
        fn keyboards_are_borrowed(&self) -> bool {
            let _ = self;
            hid::keyboards(&Codes::Untouched)
                .iter()
                .any(|k| k.meaning.caps_is_borrowed)
        }
    }

    #[test]
    fn the_loop_sleeps_until_its_time_or_until_it_is_woken() {
        let mut real = Real::open(&Arc::new(Front::default())).unwrap();
        // A keyboard may be reported at the start.
        real.sleep(Some(now() + 50_000));
        let start = Instant::now();
        real.sleep(Some(now() + 30_000));
        assert!(start.elapsed() >= Duration::from_millis(30));
        let wake = real.waker();
        std::thread::spawn(move || wake());
        real.sleep(None);
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn only_one_gets_the_lock() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("lock");
        let first = lock(&file).unwrap();
        assert!(first.is_some());
        assert!(lock(&file).unwrap().is_none());
        drop(first);
        assert!(lock(&file).unwrap().is_some());
        assert!(temporary_folder().unwrap().is_dir());
    }
}
