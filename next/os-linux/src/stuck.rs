//! Keys that stay down for the other programs.
//!
//! They saw the key go down, and then this process took the keyboard: the
//! release came to nobody but us, and nothing ever ends it. The kernel does let
//! a program say keys in the name of a keyboard, but a release of a key that
//! *is* up it throws away. So the key goes down once more while the keyboard is
//! still ours, which nobody else sees, and comes up when it is not. The others
//! get the release that they miss, and no press.
//!
//! This has a price that the kernel sets (`input_get_disposition`): it drops a
//! press of a key that is down, so a key that somebody presses between our
//! press and our release is gone. Its release is not: see [`swallowed`].

use std::ops::Range;
use std::os::fd::{BorrowedFd, RawFd};

use evdev::{EventType, InputEvent, Key, Synchronization};
use keyrx_engine::Micros;

use crate::clock;
use crate::handover::is_key;
use crate::node::is_loss;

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

/// Says that `codes` go down, and returns the time just before. The keyboard has
/// to be ours. A file that was opened only for reading refuses.
pub fn press(fd: RawFd, codes: &[u16]) -> std::io::Result<Micros> {
    let at = clock::now();
    say(fd, codes, 1).map(|()| at)
}

/// Says that `codes` come up, and returns the time just before. The keyboard has
/// to be free. If it is gone, nothing has to come up.
pub fn release(fd: RawFd, codes: &[u16]) -> Micros {
    let at = clock::now();
    let _ = say(fd, codes, 0);
    at
}

/// Takes our own presses of `codes` out of what the taker read after [`press`]
/// said them at `since`, and returns those that the kernel took. A key that
/// somebody pressed a moment before us is not among them: it is down, its event
/// is older, and its release will come.
///
/// Told by the time, not by our report: a report of the keyboard can come
/// between our keys and our `SYN_REPORT`. It takes our keys with it, and the
/// kernel drops the end that is left alone.
pub fn take_out(read: &mut Vec<InputEvent>, codes: &[u16], since: Micros) -> Vec<u16> {
    // If the kernel threw something away, better one release too many.
    let lost = read.iter().any(is_loss);
    let mut pressed = Vec::new();
    read.retain(|event| {
        let code = event.code();
        let ours = is_key(event)
            && event.value() == 1
            && codes.contains(&code)
            && !pressed.contains(&code)
            && clock::stamp(event.timestamp()) >= since;
        if ours {
            pressed.push(code);
        }
        !ours
    });
    if lost {
        codes.to_vec()
    } else {
        pressed
    }
}

/// Never typed from a release alone: a tap of one of these opens a menu or
/// changes what comes next.
const MODIFIERS: [Key; 8] = [
    Key::KEY_LEFTCTRL,
    Key::KEY_RIGHTCTRL,
    Key::KEY_LEFTSHIFT,
    Key::KEY_RIGHTSHIFT,
    Key::KEY_LEFTALT,
    Key::KEY_RIGHTALT,
    Key::KEY_LEFTMETA,
    Key::KEY_RIGHTMETA,
];

/// The taps that the kernel dropped because our press of the same key was on:
/// all that is left of one is a release that is not ours. `seen` is all that was
/// said of the keyboard after our presses of `codes`, in order; `on` lasts from
/// the time they were said to the time we said the releases. Returns when each
/// tap ended.
///
/// A keyboard that says "up" again for a key that is up already leaves the same
/// trace, and nothing in the events tells the two apart. So no modifier is ever
/// among the taps: a lost one is better than one that nobody typed.
pub fn swallowed<'a>(
    codes: &[u16],
    on: Range<Micros>,
    seen: impl Iterator<Item = &'a InputEvent>,
) -> Vec<(Micros, u16)> {
    let plain = |code: &u16| !MODIFIERS.contains(&Key::new(*code));
    let mut open: Vec<u16> = codes.iter().copied().filter(plain).collect();
    let mut taps = Vec::new();
    for event in seen.filter(|e| is_key(e)) {
        let at = clock::stamp(event.timestamp());
        if at >= on.start && open.contains(&event.code()) {
            open.retain(|code| *code != event.code());
            if event.value() == 0 && at < on.end {
                taps.push((at, event.code()));
            }
        }
    }
    taps
}

fn say(fd: RawFd, codes: &[u16], value: i32) -> std::io::Result<()> {
    if codes.is_empty() {
        return Ok(());
    }
    let mut bytes = Vec::new();
    for &code in codes {
        push(&mut bytes, EventType::KEY, code, value);
    }
    let report = Synchronization::SYN_REPORT.0;
    push(&mut bytes, EventType::SYNCHRONIZATION, report, 0);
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

    fn report() -> InputEvent {
        InputEvent::new(EventType::SYNCHRONIZATION, 0, 0)
    }

    /// A key event of some microsecond.
    fn key_at(at: i64, code: u16, value: i32) -> InputEvent {
        let (tv_sec, tv_usec) = (0, at);
        InputEvent::from(nix::libc::input_event {
            time: nix::libc::timeval { tv_sec, tv_usec },
            type_: EventType::KEY.0,
            code,
            value,
        })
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
        let of_somebody = [key_at(1, 29, 0), report(), key_at(2, 30, 1), report()];
        let mut read = of_somebody.to_vec();
        read.extend([key_at(10, 29, 1), report(), key_at(11, 30, 0), report()]);
        let taken = take_out(&mut read, &[29, 42], 10);
        assert_eq!(taken, [29], "42 was down already");
        assert_eq!(keys(&read), [(29, 0), (30, 1), (30, 0)]);
    }

    /// A report of the keyboard came between our keys and the end of ours: it
    /// took our keys with it, and the kernel drops the end that is left alone.
    #[test]
    fn our_press_is_found_in_a_report_of_the_keyboard() {
        let mut read = vec![key_at(10, 29, 1), key_at(10, 30, 1), report()];
        assert_eq!(take_out(&mut read, &[29], 10), [29]);
        assert_eq!(keys(&read), [(30, 1)]);
    }

    #[test]
    fn a_press_that_the_kernel_did_not_take_is_not_ours() {
        // Somebody was faster, so the kernel threw ours away.
        let mut read = vec![key_at(8, 29, 0), report(), key_at(9, 29, 1), report()];
        assert_eq!(take_out(&mut read, &[29], 10), [0_u16; 0]);
        assert_eq!(keys(&read), [(29, 0), (29, 1)]);
        read.push(lost());
        assert_eq!(take_out(&mut read, &[29], 10), [29], "nobody knows");
    }

    /// Somebody holds the key, so the kernel dropped our press, and the key repeats.
    /// Nobody has to release it for them.
    #[test]
    fn a_repeat_is_not_our_press() {
        let mut read = vec![key_at(11, 29, 2), report()];
        assert_eq!(take_out(&mut read, &[29], 10), [0_u16; 0]);
        assert_eq!(keys(&read), [(29, 2)]);
        // Ours repeats, too: one press was ours, and nothing else is taken out.
        let mut read = vec![key_at(10, 29, 1), key_at(11, 29, 2), key_at(12, 29, 0)];
        read.push(key_at(13, 29, 1));
        assert_eq!(take_out(&mut read, &[29], 10), [29]);
        assert_eq!(keys(&read), [(29, 2), (29, 0), (29, 1)]);
    }

    /// A keyboard can say "up" for a key that is up already, which ends our
    /// press and looks like the rest of a tap.
    #[test]
    fn a_release_alone_is_never_a_tap_of_a_modifier() {
        // Control, Shift, Alt and Meta, left and right, and a letter.
        let all = [29, 97, 42, 54, 56, 100, 125, 126, 30];
        let seen: Vec<_> = all.iter().map(|&code| key_at(11, code, 0)).collect();
        assert_eq!(swallowed(&all, 10..20, seen.iter()), [(11, 30)]);
    }

    #[test]
    fn a_release_that_is_not_ours_shows_a_tap_that_was_dropped() {
        let after = |seen: &[InputEvent]| swallowed(&[30, 31], 10..20, seen.iter());
        assert_eq!(after(&[key_at(12, 30, 0)]), [(12, 30)]);
        // Two taps: the second one was not dropped.
        let seen = [key_at(12, 30, 0), key_at(13, 30, 1), key_at(14, 30, 0)];
        assert_eq!(after(&seen), [(12, 30)]);
        assert_eq!(after(&[key_at(20, 30, 0)]), [], "ours");
        assert_eq!(after(&[key_at(9, 30, 0)]), [], "before our press");
        assert_eq!(after(&[key_at(12, 33, 0), key_at(13, 31, 2)]), []);
    }
}
