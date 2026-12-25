//! How keys are sent, so that the programs get what they would get without
//! keyrx. Windows changes some keys by what is down, and it does so for the
//! real key, which the hook stops, and again for the one that is sent.
//!
//! - `CapsLock` on a Japanese layout: see [`crate::front::ASK_FOR_RELEASE`].
//! - The number pad with `NumLock`: beside Shift, Windows lets Shift go up, gives
//!   an arrow, and presses Shift again. It does that once, for the real key; the
//!   one that is sent would be Shift with an arrow, which selects text.

use crate::front::{ASKS_FOR_RELEASE, OURS};
use crate::gate::Verdict;
use crate::keys::{Place, Raw, CAPS_LOCK, VK_CAPITAL};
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

const SHIFTS: [Place; 2] = [Place(0x2A), Place(0x36)];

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

/// What is known about both Shift keys and the number pad.
#[derive(Debug, Default)]
pub struct Sender {
    /// Windows let it go up for a real key of the number pad.
    lifted: [bool; 2],
    /// The other programs believe that it is down.
    seen_down: [bool; 2],
    /// The one that keyrx let go up for a key it sent.
    ours: Option<Place>,
    /// Keys that were sent as arrows and are down.
    arrows: Vec<Place>,
}

impl Sender {
    /// For the hook: what came, and whether the programs get it.
    pub fn saw(&mut self, raw: &Raw, verdict: Verdict) {
        let Some(side) = SHIFTS.iter().position(|shift| *shift == raw.place()) else {
            return;
        };
        if let (false, Some(lifted)) = (raw.injected, self.lifted.get_mut(side)) {
            *lifted = raw.is_made_up() && !raw.down;
        }
        if let (Verdict::Pass, Some(seen)) = (verdict, self.seen_down.get_mut(side)) {
            *seen = raw.down;
        }
    }

    fn to_lift(&self) -> Option<Place> {
        let mut sides = SHIFTS.iter().zip(self.lifted.iter().zip(&self.seen_down));
        let side = sides.find(|(_, (lifted, seen))| **lifted && **seen);
        side.map(|(shift, _)| *shift)
    }

    /// What to send for these.
    pub fn events(&mut self, presses: &[Press]) -> Vec<Event> {
        let mut events = Vec::with_capacity(presses.len() + 1);
        for press in presses {
            self.one(*press, &mut events);
        }
        events
    }

    fn one(&mut self, press: Press, events: &mut Vec<Event>) {
        let Press { place, down } = press;
        let mut event = Event::of(press);
        if SHIFTS.contains(&place) {
            // It moves itself now. The key of the number pad goes on as Windows
            // sees it.
            self.ours = None;
            self.arrows.clear();
        } else if let (true, Some(vk)) = (self.is_arrow(press), arrow(place)) {
            event.vk = Some(vk);
            if down && !self.arrows.contains(&place) {
                self.arrows.push(place);
                if let (None, Some(shift)) = (self.ours, self.to_lift()) {
                    self.ours = Some(shift);
                    events.push(Event::more(shift, false));
                }
            }
            events.push(event);
            if !down {
                self.arrows.retain(|key| *key != place);
                if self.arrows.is_empty() {
                    self.shift_comes_back(events);
                }
            }
            return;
        } else if down {
            self.shift_comes_back(events);
        }
        if down && place == CAPS_LOCK {
            // With a release before it, it is again what it is without keyrx,
            // whatever was asked. The hook stops this one.
            let release = Press { place, down: false };
            events.push(Event::hidden(release, ASKS_FOR_RELEASE));
        }
        events.push(event);
    }

    fn is_arrow(&self, press: Press) -> bool {
        let lifts = self.ours.is_some() || self.to_lift().is_some();
        self.arrows.contains(&press.place) || press.down && press.place.is_on_the_pad() && lifts
    }

    fn shift_comes_back(&mut self, events: &mut Vec<Event>) {
        events.extend(self.ours.take().map(|shift| Event::more(shift, true)));
    }
}
