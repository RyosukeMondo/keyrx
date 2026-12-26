//! Keys that stay down for the other programs.
//!
//! They saw the key go down, and then this process took the keyboard: the
//! release came to nobody but us, and nothing ever ends it. The kernel does let
//! a program say keys in the name of a keyboard, but a release of a key that
//! *is* up it throws away. So the key goes down once more while the keyboard is
//! still ours, which nobody else sees, and comes up when it is not. The others
//! get the release that they miss, and no press.

use std::os::fd::{BorrowedFd, RawFd};

use evdev::{EventType, InputEvent, Synchronization};

use crate::handover::is_key;
use crate::node::is_loss;

/// The value of the report that ends what we say ourselves. The kernel hands it
/// on as it is, and only if it did not throw all of the keys before it away. The
/// reports of a keyboard have 0, those of its auto-repeat 1.
const OURS: i32 = 0x6b78;

/// Keeps `down`, the keys that are down for others, after they got `seen`.
/// If the kernel could not keep all of that, it can be any key of the moment:
/// one that is in `seen` or in `more`.
pub fn note(down: &mut Vec<u16>, seen: &[InputEvent], more: &[InputEvent]) {
    for event in seen {
        if is_loss(event) {
            let keys = seen.iter().chain(more).filter(|e| is_key(e));
            for code in keys.map(InputEvent::code) {
                if !down.contains(&code) {
                    down.push(code);
                }
            }
        } else if is_key(event) {
            down.retain(|code| *code != event.code());
            if event.value() != 0 {
                down.push(event.code());
            }
        }
    }
}

/// Says that `codes` go down. The keyboard has to be ours. A file that was
/// opened only for reading refuses.
pub fn press(fd: RawFd, codes: &[u16]) -> std::io::Result<()> {
    say(fd, codes, 1, OURS)
}

/// Says that `codes` come up. The keyboard has to be free.
pub fn release(fd: RawFd, codes: &[u16]) -> std::io::Result<()> {
    say(fd, codes, 0, 0)
}

/// Takes our own presses of `codes` out of what the taker read, and returns
/// those that the kernel took. A key that somebody pressed a moment before us
/// is not among them: it is down, and its release will come.
pub fn take_out(read: &mut Vec<InputEvent>, codes: &[u16]) -> Vec<u16> {
    let is_ours = |e: &InputEvent| {
        e.event_type() == EventType::SYNCHRONIZATION
            && e.code() == Synchronization::SYN_REPORT.0
            && e.value() == OURS
    };
    let Some(end) = read.iter().rposition(is_ours) else {
        // If the kernel threw the report away, better one release too many.
        let lost = read.iter().any(is_loss);
        return if lost { codes.to_vec() } else { Vec::new() };
    };
    let of_a_report = |e: &InputEvent| e.event_type() == EventType::SYNCHRONIZATION;
    let before = read.iter().take(end).rposition(of_a_report);
    let ours = before.map_or(0, |at| at + 1)..end;
    let (mut pressed, mut at) = (Vec::new(), 0);
    read.retain(|event| {
        let is_it = ours.contains(&at) && is_key(event) && codes.contains(&event.code());
        at += 1;
        if is_it {
            pressed.push(event.code());
        }
        !is_it
    });
    pressed
}

fn say(fd: RawFd, codes: &[u16], value: i32, end: i32) -> std::io::Result<()> {
    if codes.is_empty() {
        return Ok(());
    }
    let mut bytes = Vec::new();
    for &code in codes {
        push(&mut bytes, EventType::KEY, code, value);
    }
    let report = Synchronization::SYN_REPORT.0;
    push(&mut bytes, EventType::SYNCHRONIZATION, report, end);
    write(fd, &bytes)
}

/// One `struct input_event`. The kernel puts its own time in.
fn push(bytes: &mut Vec<u8>, kind: EventType, code: u16, value: i32) {
    bytes.resize(bytes.len() + size_of::<nix::libc::timeval>(), 0);
    bytes.extend(kind.0.to_ne_bytes());
    bytes.extend(code.to_ne_bytes());
    bytes.extend(value.to_ne_bytes());
}

#[allow(unsafe_code)]
fn write(fd: RawFd, bytes: &[u8]) -> std::io::Result<()> {
    // SAFETY: the caller keeps the keyboard open. If it did not, the call
    // would only fail.
    let file = unsafe { BorrowedFd::borrow_raw(fd) };
    nix::unistd::write(file, bytes)
        .map(drop)
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: u16, value: i32) -> InputEvent {
        InputEvent::new(EventType::KEY, code, value)
    }

    fn report(value: i32) -> InputEvent {
        InputEvent::new(EventType::SYNCHRONIZATION, 0, value)
    }

    fn lost() -> InputEvent {
        InputEvent::new(EventType::SYNCHRONIZATION, 3, 0)
    }

    fn keys(events: &[InputEvent]) -> Vec<(u16, i32)> {
        let keys = events.iter().filter(|e| is_key(e));
        keys.map(|e| (e.code(), e.value())).collect()
    }

    #[test]
    fn what_is_down_for_the_others() {
        let after = |before: &[u16], seen: &[InputEvent], more: &[InputEvent]| {
            let mut down = before.to_vec();
            note(&mut down, seen, more);
            down
        };
        assert_eq!(after(&[], &[key(30, 1), key(31, 1), key(30, 0)], &[]), [31]);
        assert_eq!(
            after(&[29], &[key(30, 1), key(30, 2)], &[key(9, 1)]),
            [29, 30]
        );
        assert_eq!(after(&[29], &[key(29, 0)], &[]), [0_u16; 0]);
        // It is not known what was thrown away, but what came later is.
        let seen = [lost(), key(30, 0), key(31, 1)];
        assert_eq!(after(&[], &seen, &[key(32, 1)]), [32, 31]);
    }

    #[test]
    fn our_own_presses_are_nobodys() {
        let of_somebody = [key(29, 0), report(0), key(30, 1), report(0)];
        let mut read = of_somebody.to_vec();
        read.extend([key(29, 1), report(OURS), key(30, 0), report(0)]);
        assert_eq!(take_out(&mut read, &[29, 42]), [29], "42 was down already");
        assert_eq!(keys(&read), [(29, 0), (30, 1), (30, 0)]);
    }

    #[test]
    fn a_press_that_the_kernel_did_not_take_is_not_ours() {
        // Somebody was faster, so the kernel threw ours away with its report.
        let mut read = vec![key(29, 0), report(0), key(29, 1), report(0)];
        assert_eq!(take_out(&mut read, &[29]), [0_u16; 0]);
        assert_eq!(keys(&read), [(29, 0), (29, 1)]);
        read.push(lost());
        assert_eq!(take_out(&mut read, &[29]), [29], "nobody knows");
    }
}
