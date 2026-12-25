//! Who saw what while a keyboard changes hands.
//!
//! Between two calls to the kernel a key can go down or up, and a busy computer
//! can make that moment long. The clock does not tell whether an event came
//! just before a grab or just after it. So a second open file, the witness,
//! stands for all the other programs: it never grabs, and it gets exactly what
//! they get.

use std::os::fd::RawFd;

use crate::node::is_loss;
use evdev::{EventType, InputEvent};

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

/// What came to the taker only. Both lists are in the order of the kernel, and
/// the taker gets everything that the witness gets.
pub fn missed_by_others(taker: Vec<InputEvent>, witness: &[InputEvent]) -> Vec<InputEvent> {
    let mut seen = witness.iter().peekable();
    let mut missed = taker;
    missed.retain(|event| {
        // One that the taker did not read cannot hold up the others.
        while seen
            .next_if(|s| s.timestamp() < event.timestamp())
            .is_some()
        {}
        seen.next_if(|s| same(s, event)).is_none()
    });
    missed
}

pub fn is_key(event: &InputEvent) -> bool {
    event.event_type() == EventType::KEY
}

/// The keys that are down for somebody who saw this and knew of none before.
/// `None`: the kernel had more to say than it could keep.
pub fn left_down(seen: &[InputEvent]) -> Option<Vec<u16>> {
    let mut down: Vec<u16> = Vec::new();
    for event in seen {
        if is_loss(event) {
            return None;
        }
        if is_key(event) {
            down.retain(|code| *code != event.code());
            if event.value() != 0 {
                down.push(event.code());
            }
        }
    }
    Some(down)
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

    #[test]
    fn what_the_others_did_not_get_is_found() {
        let all = [key(1, 30, 1), key(2, 30, 0), key(3, 30, 1), key(4, 30, 0)];
        let missed = |seen: &[InputEvent]| times(&missed_by_others(all.to_vec(), seen));
        assert_eq!(missed(&[]), [1, 2, 3, 4]);
        assert_eq!(missed(&all[..1]), [2, 3, 4], "before a grab");
        assert_eq!(missed(&all[2..]), [1, 2], "after giving back");
        assert_eq!(missed(&all), []);
        // The witness was read last and saw one more.
        assert_eq!(missed(&[all[3], key(5, 30, 1)]), [1, 2, 3]);
        // One the taker never read.
        assert_eq!(missed(&[key(0, 9, 1), all[0]]), [2, 3, 4]);
    }

    #[test]
    fn two_events_of_one_moment_are_told_apart() {
        let all = vec![key(1, 30, 1), key(1, 31, 1), key(1, 30, 0)];
        let missed = missed_by_others(all, &[key(1, 31, 1)]);
        let missed: Vec<_> = missed.iter().map(|e| (e.code(), e.value())).collect();
        assert_eq!(missed, [(30, 1), (30, 0)]);
    }

    #[test]
    fn what_is_left_down_for_the_others() {
        let down = |seen: &[InputEvent]| left_down(seen);
        assert_eq!(
            down(&[key(1, 30, 1), key(2, 31, 1), key(3, 30, 0)]),
            Some(vec![31])
        );
        assert_eq!(down(&[key(1, 30, 0)]), Some(vec![]));
        let lost = InputEvent::new(evdev::EventType::SYNCHRONIZATION, 3, 0);
        assert_eq!(down(&[lost]), None);
    }
}
