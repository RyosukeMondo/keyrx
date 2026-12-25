//! One keyboard: `/dev/input/eventN`.

use std::io::ErrorKind;
use std::os::fd::BorrowedFd;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use evdev::{InputEvent, InputEventKind, Synchronization};
use keyrx_engine::Micros;
use keyrx_host::os::{KeyboardId, OsError, Signal, State};

use crate::clock;
use crate::handover::{grab, is_key, left_down, missed_before_return, missed_since_grab, ungrab};
use crate::keys::key_of;
use crate::node::Node;
use crate::sync::{Raw, Sync};

/// Reads in a row before other work gets its turn.
const READS: usize = 64;

/// So long nothing may be typed before a keyboard is taken. The loop waits for
/// it, but only when a keyboard is taken.
const QUIET: Duration = Duration::from_millis(2);

/// How often a keyboard is read while the kernel gives it back.
const MEANWHILE: Duration = Duration::from_micros(500);

/// While a key is down, the kernel is asked this often whether it still is.
const CHECK: Micros = 500_000;

pub struct Input {
    pub id: KeyboardId,
    device: Node,
    /// Sees what all other programs see: see [`crate::handover`].
    witness: Node,
    pub taken: bool,
    /// A key went down just before the grab: try again even if nothing more
    /// is said.
    try_again: bool,
    /// Typed after the grab and read together with it.
    early: Vec<InputEvent>,
    sync: Sync,
    checked: Micros,
}

/// How [`Input::take`] ended.
pub enum Grab {
    Yes,
    /// Not taken: the others would not see the release of a key.
    KeysDown,
    /// The same, and these presses came to nobody else. They have to be typed
    /// for the others.
    Missed(Vec<u16>),
}

/// How reading ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Read {
    /// Nothing is left.
    All,
    /// There is more; everything up to this time was read.
    UpTo(Micros),
    /// The keyboard is gone.
    Gone,
}

fn refused(path: &Path, error: &std::io::Error) -> OsError {
    let path = path.display();
    OsError(match error.kind() {
        ErrorKind::PermissionDenied => {
            format!("no right to read {path}; see next/os-linux/system/README.md for the group and the udev rule")
        }
        ErrorKind::ResourceBusy => "another program holds it".into(),
        _ => format!("{path}: {error}"),
    })
}

impl Input {
    pub fn open(id: KeyboardId, path: &Path) -> Result<Self, OsError> {
        let open = || Node::open(path).map_err(|e| refused(path, &e));
        Ok(Self {
            id,
            device: open()?,
            witness: open()?,
            taken: false,
            try_again: false,
            early: Vec::new(),
            sync: Sync::default(),
            checked: 0,
        })
    }

    /// To wait on.
    #[allow(unsafe_code)]
    pub fn fd(&self) -> BorrowedFd<'_> {
        // SAFETY: `device` keeps the file open for as long as `self` is
        // borrowed.
        unsafe { BorrowedFd::borrow_raw(self.device.fd()) }
    }

    pub const fn since(&self) -> Micros {
        self.device.since()
    }

    /// Takes it if no key is down and nobody types.
    ///
    /// The others must have seen the release of every key: from the grab on
    /// they see nothing. The kernel says that a key is up a moment before it
    /// hands the release out, so nothing may happen for a while after looking.
    /// A key can still go down just before the grab. The witness tells.
    pub fn take(&mut self, path: &Path) -> Result<Grab, OsError> {
        let taken = self.try_to_take();
        taken.map_err(|e| refused(path, &e))
    }

    fn try_to_take(&mut self) -> std::io::Result<Grab> {
        self.try_again = false;
        self.witness.read_all(&mut Vec::new())?;
        if !self.device.keys_down()?.is_empty() {
            return Ok(Grab::KeysDown);
        }
        std::thread::sleep(QUIET);
        let (mut mine, mut theirs) = (Vec::new(), Vec::new());
        self.device.read_all(&mut mine)?;
        self.witness.read_all(&mut theirs)?;
        if mine.iter().chain(&theirs).any(is_key) {
            self.try_again = true;
            return Ok(Grab::KeysDown);
        }
        grab(self.device.fd())?;
        self.device.settle();
        let read = self.witness.read_all(&mut theirs);
        let read = read.and_then(|()| self.device.read_all(&mut mine));
        if read.is_ok() && left_down(&theirs).is_some_and(|down| down.is_empty()) {
            self.taken = true;
            self.sync = Sync::default();
            self.early = missed_since_grab(mine, &theirs);
            return Ok(Grab::Yes);
        }
        let mut missed = missed_since_grab(mine, &theirs);
        missed.extend(self.ungrab());
        read?;
        self.try_again = true;
        let missed = missed.iter().filter(|e| is_key(e) && e.value() == 1);
        Ok(Grab::Missed(missed.map(InputEvent::code).collect()))
    }

    /// There is something to do without waiting for it.
    pub fn has_work(&self) -> bool {
        self.try_again || !self.early.is_empty()
    }

    /// Reads what a taken keyboard said.
    pub fn read(&mut self, now: Micros, out: &mut Vec<(Micros, Raw)>) -> std::io::Result<Read> {
        let early = std::mem::take(&mut self.early);
        self.understand(&early, out);
        for _ in 0..READS {
            let fetched = self.device.fetch();
            let events = match fetched {
                Ok(events) => events,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    self.check(now, out);
                    return Ok(Read::All);
                }
                Err(e) if e.raw_os_error() == Some(nix::libc::ENODEV) => return Ok(Read::Gone),
                Err(e) => return Err(e),
            };
            look_at(&events, &[]);
            self.understand(&events, out);
        }
        let last = out.last().map_or(now, |(at, _)| *at);
        Ok(Read::UpTo(last))
    }

    fn understand(&mut self, events: &[InputEvent], out: &mut Vec<(Micros, Raw)>) {
        for event in events {
            let at = clock::stamp(event.timestamp());
            if let Some(raw) = understand(event) {
                // Asking the witness keeps the queue of the device.
                let witness = &self.witness;
                self.sync.take(at, raw, || witness.keys_down().ok(), out);
            }
        }
    }

    /// Nothing was left to read: see [`Sync::compare_when_idle`].
    fn check(&mut self, now: Micros, out: &mut Vec<(Micros, Raw)>) {
        if !self.sync.any_down() {
            self.checked = now;
        } else if now >= self.checked.saturating_add(CHECK) {
            if let Ok(down) = self.witness.keys_down() {
                // What came since the last read may be in the answer already.
                let mut newer = Vec::new();
                let read = self.device.read_all(&mut newer);
                if !newer.is_empty() {
                    self.understand(&newer, out);
                } else if read.is_ok() {
                    self.checked = now;
                    self.sync.compare_when_idle(now, &down, out);
                }
            }
        }
    }

    /// Whether [`Input::take`] can be tried again.
    pub fn is_ready(&mut self) -> bool {
        let _ = self.device.read_all(&mut Vec::new());
        self.try_again || self.device.keys_down().is_ok_and(|down| down.is_empty())
    }

    /// Gives it back. Closing the file would do it as well, but the kernel
    /// takes its time with that. What was typed until this moment and not read
    /// yet goes to `last`: nobody else got it.
    pub fn let_go(&mut self, last: &mut Vec<(Micros, Raw)>) {
        if !std::mem::take(&mut self.taken) {
            return;
        }
        let mut missed = std::mem::take(&mut self.early);
        // It may be gone. What was read before that counts.
        missed.extend(self.ungrab());
        self.understand(&missed, last);
    }

    /// The keyboard is free at once, but the call takes the kernel many
    /// milliseconds, and it keeps only 64 events for each file. So another
    /// thread reads both meanwhile. The call itself does not wait for a thread:
    /// a key that others saw go down has to come up for them, too.
    ///
    /// Returns what nobody else got.
    fn ungrab(&mut self) -> Vec<InputEvent> {
        let (mut mine, mut theirs) = (Vec::new(), Vec::new());
        let (device, witness) = (&mut self.device, &mut self.witness);
        let (fd, done) = (device.fd(), AtomicBool::new(false));
        let asked = std::thread::scope(|scope| {
            let read = || {
                while !done.load(Ordering::Acquire) {
                    let read = device.read_all(&mut mine);
                    held_up();
                    if read.and_then(|()| witness.read_all(&mut theirs)).is_err() {
                        break;
                    }
                    std::thread::sleep(MEANWHILE);
                }
            };
            // Without it only a flood of keys would get lost.
            let _ = std::thread::Builder::new().spawn_scoped(scope, read);
            let asked = clock::now();
            ungrab(fd);
            done.store(true, Ordering::Release);
            asked
        });
        returned();
        let _ = self.device.read_all(&mut mine);
        held_up();
        self.device.settle();
        let _ = self.witness.read_all(&mut theirs);
        look_at(&mine, &theirs);
        missed_before_return(mine, &theirs, asked)
    }
}

/// Where a busy computer can stop this process at the worst moment. A test
/// makes it happen, and looks whether the kernel had to throw something away.
#[cfg(not(test))]
const fn held_up() {}
/// The keyboard was given back this moment.
#[cfg(not(test))]
const fn returned() {}
#[cfg(not(test))]
const fn look_at(_mine: &[InputEvent], _theirs: &[InputEvent]) {}

#[cfg(test)]
use tests::{held_up, look_at, returned};

#[cfg(test)]
mod tests;

/// `None`: scan codes, lamps and the like, which mean nothing for the others.
fn understand(event: &InputEvent) -> Option<Raw> {
    let value = event.value();
    match event.kind() {
        InputEventKind::Key(key) => {
            let code = key.code();
            Some(Raw::Key { code, value })
        }
        InputEventKind::RelAxis(axis) => Some(Raw::Motion {
            axis: axis.0,
            by: value,
        }),
        InputEventKind::Synchronization(Synchronization::SYN_REPORT) => Some(Raw::Report),
        InputEventKind::Synchronization(Synchronization::SYN_DROPPED) => Some(Raw::Dropped),
        _ => None,
    }
}

/// What the host is told. Auto-repeat of a key with a name is left out: the
/// desktop repeats the keys it gets by itself.
pub fn signal(raw: Raw) -> Option<Signal> {
    match raw {
        Raw::Key { code, value } => match (key_of(code), value) {
            (Some(_), 2) => None,
            (Some(key), value) => Some(Signal::Key {
                key,
                press: value == 1,
            }),
            (None, value) => Some(Signal::Unnamed {
                code: code.into(),
                state: match value {
                    0 => State::Up,
                    1 => State::Down,
                    _ => State::Repeat,
                },
            }),
        },
        Raw::Motion { axis, by } => Some(Signal::Motion { axis, by }),
        Raw::Report | Raw::Dropped => None,
    }
}
