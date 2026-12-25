//! One keyboard: `/dev/input/eventN`.

use std::io::ErrorKind;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::path::Path;
use std::time::Duration;

use evdev::raw_stream::RawDevice;
use evdev::{EventType, InputEvent, InputEventKind, Synchronization};
use keyrx_engine::Micros;
use keyrx_host::os::{KeyboardId, OsError, Signal, State, Taken};
use nix::fcntl::{fcntl, FcntlArg, OFlag};

use crate::clock;
use crate::keys::key_of;
use crate::sync::{Raw, Sync};

/// Reads in a row before other work gets its turn.
const READS: usize = 64;

/// So long nothing may be typed before a keyboard is taken. The loop waits for
/// it, but only when a keyboard is taken.
const QUIET: Duration = Duration::from_millis(2);

/// While a key is down, the kernel is asked this often whether it still is.
const CHECK: Micros = 500_000;

pub struct Input {
    pub id: KeyboardId,
    device: RawDevice,
    pub taken: bool,
    /// A key went down just before the grab: try again even if nothing more
    /// is said.
    try_again: bool,
    /// Typed after the grab and read together with it.
    early: Vec<InputEvent>,
    sync: Sync,
    checked: Micros,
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
        let open = || -> std::io::Result<RawDevice> {
            let device = RawDevice::open(path)?;
            let flags = fcntl(device.as_raw_fd(), FcntlArg::F_GETFL)?;
            let flags = OFlag::from_bits_retain(flags) | OFlag::O_NONBLOCK;
            fcntl(device.as_raw_fd(), FcntlArg::F_SETFL(flags))?;
            clock::stamp_with_it(&device)?;
            Ok(device)
        };
        Ok(Self {
            id,
            device: open().map_err(|e| refused(path, &e))?,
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
        unsafe { BorrowedFd::borrow_raw(self.device.as_raw_fd()) }
    }

    /// Takes it if no key is down and nobody types.
    ///
    /// The others must have seen the release of every key: from the grab on
    /// they see nothing. The kernel says that a key is up a moment before it
    /// hands the release out, so nothing may happen for a while after looking.
    /// A key can still go down just before the grab. This file gets the same
    /// events as theirs, so one from before the grab gives that away.
    pub fn take(&mut self, path: &Path) -> Result<Taken, OsError> {
        let wrong = |e: &std::io::Error| refused(path, e);
        self.try_again = false;
        if !keys_down(&self.device).map_err(|e| wrong(&e))?.is_empty() {
            return Ok(Taken::KeysDown);
        }
        std::thread::sleep(QUIET);
        let mut early = Vec::new();
        self.read_all(&mut early).map_err(|e| wrong(&e))?;
        if early.iter().any(is_key) {
            self.try_again = true;
            return Ok(Taken::KeysDown);
        }
        self.device.grab().map_err(|e| wrong(&e))?;
        let grabbed = clock::now();
        let read = self.read_all(&mut early);
        let too_early = |e: &InputEvent| is_key(e) && clock::stamp(e.timestamp()) <= grabbed;
        self.try_again = early.iter().any(too_early);
        if self.try_again || read.is_err() {
            let _ = self.device.ungrab();
            return read.map(|()| Taken::KeysDown).map_err(|e| wrong(&e));
        }
        self.taken = true;
        self.sync = Sync::default();
        self.early = early;
        Ok(Taken::Yes)
    }

    fn read_all(&mut self, into: &mut Vec<InputEvent>) -> std::io::Result<()> {
        loop {
            match self.device.fetch_events() {
                Ok(events) => into.extend(events),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e) => return Err(e),
            }
        }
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
            let fetched = self.device.fetch_events().map(Iterator::collect);
            let events: Vec<InputEvent> = match fetched {
                Ok(events) => events,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    self.check(now, out);
                    return Ok(Read::All);
                }
                Err(e) if e.raw_os_error() == Some(nix::libc::ENODEV) => return Ok(Read::Gone),
                Err(e) => return Err(e),
            };
            self.understand(&events, out);
        }
        let last = out.last().map_or(now, |(at, _)| *at);
        Ok(Read::UpTo(last))
    }

    fn understand(&mut self, events: &[InputEvent], out: &mut Vec<(Micros, Raw)>) {
        for event in events {
            let at = clock::stamp(event.timestamp());
            if let Some(raw) = understand(event) {
                let device = &self.device;
                self.sync.take(at, raw, || keys_down(device).ok(), out);
            }
        }
    }

    /// Nothing was left to read: see [`Sync::compare_when_idle`].
    fn check(&mut self, now: Micros, out: &mut Vec<(Micros, Raw)>) {
        if !self.sync.any_down() {
            self.checked = now;
        } else if now >= self.checked.saturating_add(CHECK) {
            self.checked = now;
            if let Ok(down) = keys_down(&self.device) {
                self.sync.compare_when_idle(now, &down, out);
            }
        }
    }

    /// Whether [`Input::take`] can be tried again.
    pub fn is_ready(&mut self) -> bool {
        while self.device.fetch_events().is_ok_and(|e| e.count() > 0) {}
        self.try_again || keys_down(&self.device).is_ok_and(|down| down.is_empty())
    }

    /// Gives it back. Closing the file would do it as well, but the kernel
    /// takes its time with that.
    pub fn let_go(&mut self) {
        // If this fails, the file is closed next.
        let _ = self.device.ungrab();
        self.taken = false;
    }
}

fn is_key(event: &InputEvent) -> bool {
    event.event_type() == EventType::KEY
}

/// Asking also drops the key events that were not read yet.
fn keys_down(device: &RawDevice) -> std::io::Result<Vec<u16>> {
    let keys = device.get_key_state()?;
    Ok(keys.iter().map(|k| k.code()).collect())
}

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
