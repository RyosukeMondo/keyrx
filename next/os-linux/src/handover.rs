//! Who saw what while a keyboard changes hands.
//!
//! Between two calls to the kernel a key can go down or up, and a busy computer
//! can make that moment long. The clock does not tell whether an event came
//! just before a grab or just after it. So a second open file, the witness,
//! stands for all the other programs: it never grabs, and it gets exactly what
//! they get.

use std::os::fd::RawFd;

use evdev::{EventType, InputEvent};
use keyrx_engine::Micros;

use crate::clock;
use crate::node::is_loss;

/// `EVIOCGRAB` of `linux/input.h`.
#[allow(unsafe_code)]
mod ioctl {
    nix::ioctl_write_int!(grab, b'E', 0x90);
}

/// Takes a keyboard. Not with `RawDevice::grab`: that one remembers that it
/// was called and does nothing the second time, and it does not know of
/// [`ungrab`]. Every key was typed twice then.
#[allow(unsafe_code)]
pub fn grab(fd: RawFd) -> std::io::Result<()> {
    // SAFETY: as below.
    unsafe { ioctl::grab(fd, 1) }.map(drop).map_err(Into::into)
}

/// Gives a keyboard back, from any thread.
#[allow(unsafe_code)]
pub fn ungrab(fd: RawFd) {
    // SAFETY: the call takes a number and no memory of ours. If `fd` were not
    // a keyboard any more, it would only fail.
    let _ = unsafe { ioctl::grab(fd, 0) };
}

fn same(a: &InputEvent, b: &InputEvent) -> bool {
    let of = |e: &InputEvent| (e.timestamp(), e.event_type(), e.code(), e.value());
    of(a) == of(b)
}

/// Where `event` would be among `all`, by its time.
fn by_time(all: &[InputEvent], event: &InputEvent) -> usize {
    all.partition_point(|e| e.timestamp() < event.timestamp())
}

/// How many are the same from the beginning. A mark of a loss ends it: each file
/// loses events of its own.
fn alike<'a>(
    a: impl Iterator<Item = &'a InputEvent>,
    b: impl Iterator<Item = &'a InputEvent>,
) -> usize {
    a.zip(b)
        .take_while(|(a, b)| same(a, b) && !is_loss(a))
        .count()
}

/// What came to the taker only, when it took the keyboard: all after the last
/// that the witness got. The witness was read after the grab, so it is the last
/// for all others. What the kernel could not keep for it is older.
pub fn missed_since_grab(mut taker: Vec<InputEvent>, witness: &[InputEvent]) -> Vec<InputEvent> {
    let Some(end) = witness.iter().rposition(|e| !is_loss(e)) else {
        return taker;
    };
    let (seen, _) = witness.split_at(end + 1);
    // Reports of one microsecond are all the same. What came before them tells
    // which of them it is.
    let before = |at: &usize| {
        let (all, _) = taker.split_at(at + 1);
        alike(all.iter().rev(), seen.iter().rev())
    };
    let place = (0..taker.len())
        .filter(|at| before(at) > 0)
        .max_by_key(before);
    let from = match (place, seen.last()) {
        (Some(at), _) => at + 1,
        (None, Some(last)) => by_time(&taker, last),
        (None, None) => 0,
    };
    taker.split_off(from.min(taker.len()))
}

/// What came to the taker only, when it gave the keyboard back: all before the
/// first that the witness got. From that one on the others get everything, also
/// what the witness itself misses.
///
/// The kernel keeps only 64 events for each file. If this process was stopped
/// for so long that the first ones for the witness are gone, `asked` decides:
/// the time just before the kernel was asked. A key of the moment between that
/// and the change can be lost then. The other way, by what the witness has,
/// typed whole words twice.
pub fn missed_before_return(
    mut taker: Vec<InputEvent>,
    witness: &[InputEvent],
    asked: Micros,
) -> Vec<InputEvent> {
    let until = match witness.first() {
        None => taker.len(),
        Some(first) if is_loss(first) => {
            taker.partition_point(|e| clock::stamp(e.timestamp()) < asked)
        }
        Some(first) => {
            // As above, by what comes after. The first of equals: a key that is
            // lost is better than one that is typed twice.
            let after = |at: &usize| {
                let (_, rest) = taker.split_at(*at);
                alike(rest.iter(), witness.iter())
            };
            let places = (0..taker.len()).rev().filter(|at| after(at) > 0);
            places
                .max_by_key(after)
                .unwrap_or_else(|| by_time(&taker, first))
        }
    };
    taker.truncate(until);
    taker
}

pub fn is_key(event: &InputEvent) -> bool {
    event.event_type() == EventType::KEY
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing)]
    use super::*;
    use nix::libc::{input_event, timeval};

    /// A key event of some microsecond.
    fn key(at: i64, code: u16, value: i32) -> InputEvent {
        let (tv_sec, tv_usec, type_) = (0, at, EventType::KEY.0);
        let time = timeval { tv_sec, tv_usec };
        InputEvent::from(input_event {
            time,
            type_,
            code,
            value,
        })
    }

    fn times(events: &[InputEvent]) -> Vec<u128> {
        let since = |e: &InputEvent| e.timestamp().duration_since(std::time::UNIX_EPOCH);
        let since = events.iter().map(|e| since(e).unwrap_or_default());
        since.map(|t| t.as_micros()).collect()
    }

    fn loss(at: i64) -> InputEvent {
        let (tv_sec, tv_usec, type_) = (0, at, EventType::SYNCHRONIZATION.0);
        let (time, code, value) = (timeval { tv_sec, tv_usec }, 3, 0);
        InputEvent::from(input_event {
            time,
            type_,
            code,
            value,
        })
    }

    fn five() -> Vec<InputEvent> {
        (1..=5).map(|at| key(at, 30, (at % 2) as i32)).collect()
    }

    #[test]
    fn all_after_the_last_before_a_grab_is_missed() {
        let all = five();
        let missed = |seen: &[InputEvent]| times(&missed_since_grab(five(), seen));
        assert_eq!(missed(&[]), [1, 2, 3, 4, 5]);
        assert_eq!(missed(&all[..2]), [3, 4, 5]);
        assert_eq!(missed(&[loss(2), all[1]]), [3, 4, 5], "older ones are gone");
        assert_eq!(missed(&all), []);
        // One the taker never read.
        assert_eq!(missed(&[key(0, 9, 1)]), [1, 2, 3, 4, 5]);
        assert_eq!(missed(&[key(9, 9, 1)]), []);
    }

    #[test]
    fn all_before_the_first_after_giving_back_is_missed() {
        let all = five();
        let missed = |seen: &[InputEvent]| times(&missed_before_return(five(), seen, 2));
        assert_eq!(missed(&[]), [1, 2, 3, 4, 5]);
        assert_eq!(missed(&all[2..]), [1, 2]);
        // The witness lost some later on; the others did not.
        assert_eq!(missed(&[all[2], loss(4), all[4]]), [1, 2]);
        assert_eq!(missed(&[loss(4), all[4]]), [1], "by the time");
        // The witness was read last and saw one more.
        assert_eq!(missed(&[key(6, 30, 0)]), [1, 2, 3, 4, 5]);
    }

    fn report(at: i64) -> InputEvent {
        let (tv_sec, tv_usec, type_) = (0, at, EventType::SYNCHRONIZATION.0);
        let (time, code, value) = (timeval { tv_sec, tv_usec }, 0, 0);
        InputEvent::from(input_event {
            time,
            type_,
            code,
            value,
        })
    }

    /// Two strokes within one microsecond end with the same report.
    #[test]
    fn a_key_of_the_same_moment_that_the_others_got_is_not_missed() {
        let seen = [key(1, 42, 1), report(1), key(1, 56, 1), report(1)];
        let mut taker = seen.to_vec();
        taker.extend([key(9, 30, 1), report(9)]);
        assert_eq!(times(&missed_since_grab(taker, &seen)), [9, 9]);
    }

    /// The keyboard changes hands between the reports of one microsecond.
    #[test]
    fn a_key_of_the_same_moment_that_nobody_got_is_missed() {
        let all = [
            [key(1, 30, 1), report(1)],
            [key(1, 30, 0), report(1)],
            [key(1, 48, 1), report(1)],
        ]
        .concat();
        for cut in [2, 4, 6] {
            let missed = missed_since_grab(all.clone(), &all[..cut]);
            assert_eq!(missed.len(), all.len() - cut, "taken after {cut}");
        }
        // Both begin with the same mark of the scan code.
        let scan = InputEvent::new(EventType::MISC, 4, 30);
        let scan = same_moment(scan, 1);
        let all = [
            [scan, key(1, 30, 1), report(1)],
            [scan, key(1, 30, 0), report(1)],
        ]
        .concat();
        for cut in [0, 3] {
            let missed = missed_before_return(all.clone(), &all[cut..], 0);
            assert_eq!(missed.len(), cut, "given back after {cut}");
        }
    }

    /// Each file loses events of its own, so two marks of a loss prove nothing.
    #[test]
    fn marks_of_a_loss_do_not_tell_where_a_keyboard_changed_hands() {
        let taker = vec![loss(1), report(1), key(1, 48, 1), report(1)];
        let missed = missed_since_grab(taker, &[loss(1), report(1)]);
        assert_eq!(times(&missed), [0_u128; 0], "it would be typed twice");
    }

    fn same_moment(event: InputEvent, at: i64) -> InputEvent {
        let (tv_sec, tv_usec, type_) = (0, at, event.event_type().0);
        InputEvent::from(input_event {
            time: timeval { tv_sec, tv_usec },
            type_,
            code: event.code(),
            value: event.value(),
        })
    }

    #[test]
    fn events_of_one_moment_are_told_apart() {
        let all = vec![key(1, 30, 1), key(1, 31, 1), key(1, 30, 0)];
        let codes = |missed: Vec<InputEvent>| -> Vec<_> {
            missed.iter().map(|e| (e.code(), e.value())).collect()
        };
        let seen = [key(1, 31, 1)];
        assert_eq!(codes(missed_since_grab(all.clone(), &seen)), [(30, 0)]);
        assert_eq!(codes(missed_before_return(all, &seen, 0)), [(30, 1)]);
    }
}
