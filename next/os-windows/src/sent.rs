//! How keys are sent, so that the programs get what they would get without
//! keyrx. Windows changes some keys by what is down, and it does so for the
//! real key, which the hook stops, and again for the one that is sent.
//!
//! - `CapsLock` on a Japanese layout: see [`crate::caps::ASK_FOR_RELEASE`].
//! - The number pad with `NumLock`: beside Shift, Windows lets Shift go up, gives
//!   an arrow, and presses Shift again. It does so for the real key and for the
//!   one that is sent, and not always in the same way. So keyrx does it itself.

use crate::front::{ASKS_FOR_RELEASE, OURS, OURS_ON_THE_PAD};
use crate::keys::{Place, CAPS_LOCK, VK_CAPITAL};
use crate::machine::Press;

/// One event for Windows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Event {
    pub press: Press,
    /// The number of the key in Windows. `None`: the layout finds it by the
    /// place.
    pub vk: Option<u16>,
    pub extra: usize,
    /// It is one of the presses that were asked for.
    pub asked_for: bool,
}

impl Event {
    /// When nothing is known about other keys.
    #[must_use]
    pub fn of(press: Press) -> Self {
        // By the place, the layout would use up what it has to say about the
        // release of the real key.
        let by_number = press.place == CAPS_LOCK && !press.down;
        let vk = by_number.then_some(VK_CAPITAL as u16);
        let (extra, asked_for) = (OURS, true);
        Self {
            press,
            vk,
            extra,
            asked_for,
        }
    }

    /// Of a kind that the hook knows by `extra` and stops.
    #[must_use]
    pub fn hidden(press: Press, extra: usize) -> Self {
        Self {
            press,
            vk: None,
            extra,
            asked_for: false,
        }
    }

    fn more(place: Place, down: bool) -> Self {
        Self {
            asked_for: false,
            ..Self::of(Press { place, down })
        }
    }
}

pub const SHIFTS: [Place; 2] = [Place(0x2A), Place(0x36)];

/// The arrow or the like on a key of the number pad.
pub(crate) fn arrow(place: Place) -> Option<u16> {
    Some(match place.0 {
        0x47 => 0x24, // Home
        0x48 => 0x26, // Up
        0x49 => 0x21, // Page Up
        0x4B => 0x25, // Left
        0x4C => 0x0C, // Clear
        0x4D => 0x27, // Right
        0x4F => 0x23, // End
        0x50 => 0x28, // Down
        0x51 => 0x22, // Page Down
        0x52 => 0x2D, // Insert
        0x53 => 0x2E, // Delete
        _ => return None,
    })
}

/// The digit on the same key.
fn digit(place: Place) -> Option<u16> {
    const FIRST: u16 = 0x60;
    Some(match place.0 {
        0x47..=0x49 => FIRST + 7 + (place.0 - 0x47),
        0x4B..=0x4D => FIRST + 4 + (place.0 - 0x4B),
        0x4F..=0x51 => FIRST + 1 + (place.0 - 0x4F),
        0x52 => FIRST,
        0x53 => 0x6E, // the point
        _ => return None,
    })
}

/// What Windows would do by itself around a key of the number pad.
#[derive(Clone, Debug, Default)]
pub struct Around {
    /// The Shift keys that are down for the programs.
    pub shifts: Vec<Place>,
    pub num_lock: bool,
}

/// Remembers only which number a key went down with. Whether Shift is down is
/// asked each time: Windows moves it in more ways than can be followed.
#[derive(Debug, Default)]
pub struct Sender {
    down: Vec<(Place, u16)>,
}

impl Sender {
    /// What to send for these.
    pub fn events(&mut self, presses: &[Press], mut around: Around) -> Vec<Event> {
        let mut events = Vec::with_capacity(presses.len() + 1);
        for press in presses {
            let Press { place, down } = *press;
            if place.is_on_the_pad() {
                self.on_the_pad(*press, &around, &mut events);
                continue;
            }
            if SHIFTS.contains(&place) {
                around.shifts.retain(|shift| *shift != place);
                if down {
                    around.shifts.push(place);
                }
            }
            if down && place == CAPS_LOCK {
                // With a release before it, it is again what it is without keyrx,
                // whatever was asked. The hook stops this one.
                let release = Press { place, down: false };
                events.push(Event::hidden(release, ASKS_FOR_RELEASE));
            }
            events.push(Event::of(*press));
        }
        events
    }

    /// Shift goes up before it and comes down after it, press and release, all in
    /// one call: so Windows finds no Shift to move, and nothing is left to be
    /// done later.
    fn on_the_pad(&mut self, press: Press, around: &Around, events: &mut Vec<Event>) {
        let Press { place, down } = press;
        let shifts: &[Place] = if around.num_lock { &around.shifts } else { &[] };
        let known = self.down.iter().position(|(key, _)| *key == place);
        let known = known.map(|at| self.down.swap_remove(at).1);
        let vk = match (down, shifts.is_empty()) {
            (false, _) => known,
            (true, false) => arrow(place),
            // A Shift that only the hand holds, not the programs, would make an
            // arrow of it.
            (true, true) => digit(place).filter(|_| around.num_lock),
        };
        if let (true, Some(vk)) = (down, vk) {
            self.down.push((place, vk));
        }
        events.extend(shifts.iter().map(|shift| Event::more(*shift, false)));
        let extra = OURS_ON_THE_PAD;
        events.push(Event {
            vk,
            extra,
            ..Event::of(press)
        });
        events.extend(shifts.iter().map(|shift| Event::more(*shift, true)));
    }
}
