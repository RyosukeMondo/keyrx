//! Shift around keys of the number pad, as seen in Windows 11
//! (`docs/rebuild/29-windows-host.md`, "Shift with the number pad").

use super::{Pc, FOREIGN, MADE_UP, SHIFTS};
use crate::keys::{Place, Raw};
use crate::machine::Press;
use crate::sent::Event;

/// Of an event that Windows made up and says so.
fn marked() -> Raw {
    Raw {
        scan: MADE_UP,
        ..Raw::default()
    }
}

impl Pc {
    #[must_use]
    pub fn lamp(&self) -> bool {
        self.world().lamp
    }

    /// The lamp of the number pad is on.
    pub fn num_lock_on(&self) {
        self.world().num_lock = true;
    }

    /// Windows moves this Shift for a key of the number pad.
    fn shift_moves(&self, place: Place, down: bool, how: Raw) {
        self.move_raw(place, down);
        let raw = Raw {
            scan: u32::from(place.0) | how.scan,
            vk: 0xA0 + u32::from(place == SHIFTS[1]),
            down,
            ..how
        };
        self.event(&raw, place, false);
    }

    fn lift(&self) {
        let shift = {
            let mut world = self.world();
            let shift = world.raw.iter().copied().find(|p| SHIFTS.contains(p));
            world.lifted = shift;
            shift
        };
        if let Some(shift) = shift {
            self.shift_moves(shift, false, marked());
        }
    }

    /// Another key moves, so Shift comes back first, and says that it is made up.
    fn give_back(&self) {
        let lifted = self.world().lifted.take();
        if let Some(shift) = lifted {
            self.shift_moves(shift, true, marked());
        }
    }

    /// After the release of a key of the number pad it comes back like a key that
    /// a hand presses, without any mark; if a program sent that release, like one
    /// that a program sends (seen in Windows 11, `29-windows-host.md`).
    fn give_back_after(&self, extra: usize) {
        let (lifted, chance) = {
            let mut world = self.world();
            (world.lifted.take(), world.next())
        };
        let Some(shift) = lifted else { return };
        let plain = Raw::default();
        // It says the same as the key that it came for. After the release of a
        // hand it never said that a program sent it.
        let sent = Raw {
            injected: extra != 0,
            extra,
            ..plain
        };
        let ways = match chance % 8 {
            1 => vec![marked()],
            2 => vec![plain],
            3 => vec![sent],
            4 => vec![plain, sent],
            5 => vec![sent, plain],
            _ => vec![sent],
        };
        for how in ways {
            self.shift_moves(shift, true, how);
        }
    }

    /// A key moves, by a hand or by a program.
    pub(super) fn strike(&self, event: &Event) {
        let Press { place, down } = event.press;
        self.made_up(event.extra, place, down);
        let pad = place.is_on_the_pad();
        let lifts = {
            let world = self.world();
            world.num_lock && world.lifted.is_none()
        };
        // By its number, too, and at the release as at the press.
        if !pad {
            self.give_back();
        } else if lifts {
            self.lift();
        }
        self.move_raw(place, down);
        if let Some(raw) = self.raw(event) {
            self.event(&self.as_told(raw), place, !raw.injected);
        }
        if pad && !down {
            self.give_back_after(event.extra);
        }
    }

    /// The release of such a key while Shift is up is made by Windows anew, and
    /// does not say any more that a program sent it.
    fn as_told(&self, raw: Raw) -> Raw {
        let anew = !raw.down && raw.place().is_on_the_pad() && self.world().lifted.is_some();
        Raw {
            injected: raw.injected && !anew,
            extra: if anew && raw.injected { 0 } else { raw.extra },
            ..raw
        }
    }

    /// From now on chance decides how Shift comes back: marked or not, sent or
    /// not, once or twice. Nobody knows all that Windows can do.
    pub fn fickle(&self, seed: u64) {
        self.world().chance = seed | 1;
    }

    /// Another program sends this key by its place.
    pub fn foreign(&self, place: Place, down: bool) {
        self.strike(&Event::hidden(Press { place, down }, FOREIGN));
    }
}
