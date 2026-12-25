//! One open file of a keyboard.

use std::io::ErrorKind;
use std::os::fd::{AsRawFd, RawFd};
use std::path::Path;

use evdev::raw_stream::RawDevice;
use evdev::{EventType, InputEvent, Synchronization};
use keyrx_engine::Micros;
use nix::fcntl::{fcntl, FcntlArg, OFlag};

use crate::clock;

pub struct Node {
    device: RawDevice,
    /// When it was ready.
    since: Micros,
}

/// `SYN_DROPPED`: the kernel had more to say than it could keep.
pub fn is_loss(event: &InputEvent) -> bool {
    event.event_type() == EventType::SYNCHRONIZATION
        && event.code() == Synchronization::SYN_DROPPED.0
}

impl Node {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let device = RawDevice::open(path)?;
        let flags = fcntl(device.as_raw_fd(), FcntlArg::F_GETFL)?;
        let flags = OFlag::from_bits_retain(flags) | OFlag::O_NONBLOCK;
        fcntl(device.as_raw_fd(), FcntlArg::F_SETFL(flags))?;
        clock::stamp_with_it(&device)?;
        let since = clock::now();
        Ok(Self { device, since })
    }

    /// Marks of a loss that are not newer do not count: see [`Node::fetch`].
    pub const fn since(&self) -> Micros {
        self.since
    }

    pub fn fd(&self) -> RawFd {
        self.device.as_raw_fd()
    }

    /// What can be read at once.
    ///
    /// A key typed between opening the file and setting its clock leaves the
    /// mark of a loss. The kernel hides it until the next key comes, however
    /// late that is, and whoever believes it throws that key away. So a mark
    /// that is as old as the file does not count.
    pub fn fetch(&mut self) -> std::io::Result<Vec<InputEvent>> {
        let since = self.since;
        let is_old = |e: &InputEvent| is_loss(e) && clock::stamp(e.timestamp()) <= since;
        let events = self.device.fetch_events()?;
        Ok(events.filter(|e| !is_old(e)).collect())
    }

    pub fn read_all(&mut self, into: &mut Vec<InputEvent>) -> std::io::Result<()> {
        loop {
            match self.fetch() {
                Ok(events) => into.extend(events),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e) => return Err(e),
            }
        }
    }

    /// Waits until every event that is on its way has reached all open files.
    /// The kernel hands an event to one file after the other, under a lock that
    /// this question needs, too. The lamps themselves do not matter.
    pub fn settle(&self) {
        let _ = self.device.get_led_state();
    }

    /// Asking also drops the key events of this file that were not read yet.
    pub fn keys_down(&self) -> std::io::Result<Vec<u16>> {
        let keys = self.device.get_key_state()?;
        Ok(keys.iter().map(|k| k.code()).collect())
    }
}
