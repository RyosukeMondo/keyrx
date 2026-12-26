//! Reads the taken keyboards when the loop does not: the second reader of
//! `keyrx_host::last_look`.
//!
//! Only the open file that holds a keyboard gets its keys. So this is the same
//! open file under another number, and both read from one queue.

use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::sync::{Arc, Mutex, PoisonError};

use keyrx_engine::Micros;
use keyrx_host::last_look::{LastLook, Unread};
use keyrx_host::os::KeyboardId;
use nix::libc::input_event;

use crate::keys::key_of;

/// `EVIOCGKEY` of `linux/input.h`: a bit for each key that is down.
#[allow(unsafe_code)]
mod ioctl {
    nix::ioctl_read_buf!(keys_down, b'E', 0x18, u8);
}

const EVENT: usize = std::mem::size_of::<input_event>();
const SYNCHRONIZATION: u16 = 0;
const KEY: u16 = 1;
const DROPPED: u16 = 3;

struct Open {
    id: KeyboardId,
    file: OwnedFd,
    /// See `Node::fetch`: an older mark of a loss means nothing.
    since: Micros,
}

/// The keyboards that are taken now.
#[derive(Clone, Default)]
pub struct Taken(Arc<Mutex<Vec<Open>>>);

/// What the kernel wrote: type, code and value, and when.
type Said = (Micros, u16, u16, i32);

fn understand(bytes: &[u8]) -> Option<Said> {
    let (time, rest) = bytes.split_at_checked(EVENT - 8)?;
    let (seconds, micros) = time.split_at_checked(time.len() / 2)?;
    // Four bytes on some old computers, eight on all others.
    let number = |bytes: &[u8]| match bytes.len() {
        8 => bytes.try_into().ok().map(u64::from_ne_bytes),
        _ => bytes.try_into().ok().map(|b| u32::from_ne_bytes(b).into()),
    };
    let at = number(seconds)? * 1_000_000 + number(micros)?;
    let (kind, rest) = rest.split_at_checked(2)?;
    let (code, value) = rest.split_at_checked(2)?;
    let half = |bytes: &[u8]| bytes.try_into().ok().map(u16::from_ne_bytes);
    let value = i32::from_ne_bytes(value.try_into().ok()?);
    Some((at, half(kind)?, half(code)?, value))
}

/// The files do not wait: `Node` has seen to that.
fn read_all(file: BorrowedFd) -> Vec<Said> {
    let mut all = Vec::new();
    let mut bytes = [0; EVENT * 64];
    while let Ok(count @ 1..) = nix::unistd::read(file.as_raw_fd(), &mut bytes) {
        let events = bytes.get(..count).unwrap_or_default().chunks_exact(EVENT);
        all.extend(events.filter_map(understand));
    }
    all
}

#[allow(unsafe_code)]
fn keys_down(file: BorrowedFd) -> Vec<u16> {
    let mut bits = [0_u8; 96];
    // SAFETY: the file is open for the whole call, and the kernel writes into
    // `bits` only, whose length the call has.
    if unsafe { ioctl::keys_down(file.as_raw_fd(), &mut bits) }.is_err() {
        return Vec::new();
    }
    let is_down = |code: &u16| {
        let byte = bits.get(usize::from(code / 8)).copied().unwrap_or(0);
        byte & (1 << (code % 8)) != 0
    };
    (0..768).filter(is_down).collect()
}

/// The keys that were down before `said`, if `now` are down after it.
fn before(said: &[Said], now: &[u16]) -> Vec<u16> {
    let mut before = Vec::new();
    let mut known = Vec::new();
    for &(_, _, code, value) in said.iter().filter(|s| s.1 == KEY) {
        if !known.contains(&code) {
            known.push(code);
            // The first thing it does is going up, or repeating.
            if value != 1 {
                before.push(code);
            }
        }
    }
    before.extend(now.iter().filter(|code| !known.contains(code)));
    before
}

impl Taken {
    pub fn add(&self, id: KeyboardId, file: BorrowedFd, since: Micros) {
        // Without it only the last look is missing.
        if let Ok(file) = file.as_fd().try_clone_to_owned() {
            self.forget_unless(|other| other != id);
            let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            all.push(Open { id, file, since });
        }
    }

    pub fn forget_unless(&self, is_taken: impl Fn(KeyboardId) -> bool) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|open| is_taken(open.id));
    }
}

impl LastLook for Taken {
    fn unread(&mut self) -> Unread {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut unread = Unread::default();
        for open in all.iter() {
            let said = read_all(open.file.as_fd());
            let now = keys_down(open.file.as_fd());
            add(&mut unread, (open.id, open.since), &said, &now);
        }
        unread
    }
}

/// What one keyboard `said`, and the keys that are down after it.
fn add(unread: &mut Unread, (id, since): (KeyboardId, Micros), said: &[Said], now: &[u16]) {
    let is_loss = |s: &Said| (s.1, s.2) == (SYNCHRONIZATION, DROPPED) && s.0 > since;
    unread.lost |= said.iter().any(is_loss);
    let named = |code| Some((id, key_of(code)?));
    let before = before(said, now).into_iter();
    unread.before.extend(before.filter_map(named));
    let keys = said.iter().filter(|s| s.1 == KEY && s.3 != 2);
    let key = |s: &Said| Some((s.0, id, key_of(s.2)?, s.3 == 1));
    unread.keys.extend(keys.filter_map(key));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_down_before_is_found() {
        let said = |code, value| (0, KEY, code, value);
        let all = [said(1, 0), said(2, 1), said(2, 0), said(3, 2), said(1, 1)];
        assert_eq!(before(&all, &[1, 3, 4]), [1, 3, 4]);
        assert_eq!(before(&[], &[]), [0; 0]);
    }

    #[test]
    fn a_mark_as_old_as_the_open_file_is_no_loss() {
        let unread = |at| {
            let mut unread = Unread::default();
            let said = [(at, SYNCHRONIZATION, DROPPED, 0), (at + 5, KEY, 30, 1)];
            add(&mut unread, (KeyboardId(1), 100), &said, &[30]);
            assert_eq!(unread.keys.len(), 1);
            assert_eq!(unread.keys.first().map(|key| key.0), Some(at + 5));
            unread.lost
        };
        assert!(!unread(99) && !unread(100));
        assert!(unread(101));
    }

    #[test]
    fn an_event_of_the_kernel_is_understood() {
        let mut bytes = Vec::new();
        for number in [3_i64, 14] {
            let half = (EVENT - 8) / 2;
            bytes.extend(number.to_le_bytes().iter().take(half));
        }
        bytes.extend(1_u16.to_ne_bytes());
        bytes.extend(30_u16.to_ne_bytes());
        bytes.extend((-1_i32).to_ne_bytes());
        if cfg!(target_endian = "little") {
            assert_eq!(understand(&bytes), Some((3_000_014, 1, 30, -1)));
        }
        assert_eq!(understand(&[0; 5]), None);
    }
}
