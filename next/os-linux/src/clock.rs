//! One clock for everything: `CLOCK_MONOTONIC`.
//!
//! The kernel stamps key events with the wall clock unless told otherwise, and
//! that clock jumps when the time is set.

use std::os::fd::AsRawFd;
use std::time::{SystemTime, UNIX_EPOCH};

use evdev::raw_stream::RawDevice;
use keyrx_engine::Micros;
use nix::time::{clock_gettime, ClockId};

/// `EVIOCSCLOCKID` of `linux/input.h`.
#[allow(unsafe_code)]
mod ioctl {
    nix::ioctl_write_ptr!(set_clock, b'E', 0xa0, i32);
}

pub fn now() -> Micros {
    // It cannot fail for this clock.
    let time = clock_gettime(ClockId::CLOCK_MONOTONIC);
    time.map_or(0, |t| {
        let (seconds, nanos) = (t.tv_sec().unsigned_abs(), t.tv_nsec().unsigned_abs());
        seconds * 1_000_000 + nanos / 1_000
    })
}

/// From now on the events of `device` are stamped with [`now`]. Drops what was
/// not read yet.
#[allow(unsafe_code)]
pub fn stamp_with_it(device: &RawDevice) -> nix::Result<()> {
    let clock = ClockId::CLOCK_MONOTONIC.as_raw();
    // SAFETY: `device` is open for the whole call and `clock` is the `int`
    // this ioctl reads.
    unsafe { ioctl::set_clock(device.as_raw_fd(), &clock) }.map(drop)
}

/// The time stamp of an event. evdev presents every clock as a `SystemTime`.
pub fn stamp(time: SystemTime) -> Micros {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    Micros::try_from(since.as_micros()).unwrap_or(Micros::MAX)
}
