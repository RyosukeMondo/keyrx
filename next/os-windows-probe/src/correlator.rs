//! Finds the keyboard behind a stroke of the hook from what Raw Input said so
//! far. This is the logic a remapper without a driver would need; the
//! simulation asks how often it is wrong, the probe runs it on a real PC.

use crate::stroke::{Device, Stroke};
use crate::Micros;

/// A key held on a keyboard repeats every 33 ms at the fastest, so an older
/// message belongs to another stroke.
pub const TOO_OLD: Micros = 30_000;

#[derive(Default)]
pub struct Correlator {
    /// Raw Input messages the hook has not asked for yet, oldest first.
    known: Vec<(Micros, Stroke, Device)>,
    /// Strokes decided without their message. It may still come, and must not
    /// be taken for the next stroke of the same key.
    owed: Vec<(Micros, Stroke)>,
    /// Who pressed the keys that are down.
    held: Vec<(Stroke, Device)>,
    last: Option<Device>,
}

impl Correlator {
    /// Raw Input reported a stroke.
    pub fn raw(&mut self, now: Micros, stroke: Stroke, device: Device) {
        self.forget(now);
        self.last = Some(device);
        match self.owed.iter().position(|(_, s)| *s == stroke) {
            Some(late) => {
                self.owed.remove(late);
            }
            None => self.known.push((now, stroke, device)),
        }
    }

    /// The hook asks: which keyboard? `None` while no message fits.
    pub fn device(&mut self, now: Micros, stroke: Stroke) -> Option<Device> {
        self.forget(now);
        let at = self.known.iter().position(|(_, s, _)| *s == stroke)?;
        let (_, _, device) = self.known.remove(at);
        self.settle(stroke, device);
        Some(device)
    }

    /// The hook cannot wait any longer. A release goes to the keyboard that
    /// pressed the key, a press to the keyboard used last.
    pub fn guess(&mut self, now: Micros, stroke: Stroke) -> Option<Device> {
        self.owed.push((now, stroke));
        let presser = self.held.iter().find(|(s, _)| *s == stroke.released());
        let device = match presser {
            Some((_, device)) if !stroke.down => *device,
            _ => self.last?,
        };
        self.settle(stroke, device);
        Some(device)
    }

    fn settle(&mut self, stroke: Stroke, device: Device) {
        let held = (stroke.released(), device);
        let at = self.held.iter().position(|h| *h == held);
        match (stroke.down, at) {
            (true, None) => self.held.push(held),
            (false, Some(at)) => {
                self.held.remove(at);
            }
            _ => {}
        }
    }

    fn forget(&mut self, now: Micros) {
        let fresh = |at: Micros| now.saturating_sub(at) <= TOO_OLD;
        self.known.retain(|(at, _, _)| fresh(*at));
        self.owed.retain(|(at, _)| fresh(*at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Device = Device(1);
    const B: Device = Device(2);

    fn press() -> Stroke {
        Stroke::of(30, true)
    }

    #[test]
    fn the_same_key_on_two_keyboards_is_told_apart_in_order() {
        let mut c = Correlator::default();
        c.raw(0, press(), A);
        c.raw(1, press(), B);
        assert_eq!(c.device(2, press()), Some(A));
        assert_eq!(c.device(3, press()), Some(B));
        assert_eq!(c.device(4, press()), None);
    }

    #[test]
    fn a_late_message_is_not_taken_for_the_next_stroke() {
        let mut c = Correlator::default();
        c.guess(0, press());
        c.raw(5, press(), A);
        assert_eq!(c.device(6, press()), None);
        c.raw(7, press(), B);
        assert_eq!(c.device(8, press()), Some(B));
    }

    #[test]
    fn an_old_message_is_forgotten() {
        let mut c = Correlator::default();
        c.raw(0, press(), A);
        assert_eq!(c.device(TOO_OLD + 1, press()), None);
    }

    #[test]
    fn a_guessed_release_goes_to_who_pressed_and_a_press_to_the_last() {
        let mut c = Correlator::default();
        c.raw(0, press(), A);
        c.device(0, press());
        c.raw(1, Stroke::of(31, true), B);
        assert_eq!(c.guess(2, press().released()), Some(A));
        assert_eq!(c.guess(3, press()), Some(B));
    }
}
