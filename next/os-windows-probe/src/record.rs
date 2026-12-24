//! Puts the two views of each stroke together while it happens and keeps only
//! counts.

use crate::code::Stroke;
use crate::shelf::Shelf;
use crate::step::STEPS;
use crate::tally::Tally;
use crate::Micros;

/// Number of a stroke in this run, from 1.
pub type Ticket = u64;

/// How a keyboard is connected: all that is kept of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    BuiltIn,
    Usb,
    Bluetooth,
    Remote,
    Other,
}

impl Bus {
    /// Reads it from the device name of Windows; the name itself is dropped.
    #[must_use]
    pub fn of(name: &str) -> Self {
        let name = name.to_ascii_uppercase();
        // The two are the Bluetooth services for keyboards, old and new.
        if name.contains("{00001124-") || name.contains("{00001812-") {
            Self::Bluetooth
        } else if name.contains("RDP") || name.contains("TERMINPUT") {
            Self::Remote
        } else if name.contains("ACPI#") {
            Self::BuiltIn
        } else if name.contains("HID#VID_") {
            Self::Usb
        } else {
            Self::Other
        }
    }
}

/// What is kept of a stroke of the hook until Raw Input tells about it.
#[derive(Clone, Copy)]
struct Hooked {
    ticket: Ticket,
    step: usize,
}

pub struct Record {
    pub tallies: [Tally; STEPS.len()],
    /// In order of appearance: this is what "keyboard 1" means.
    pub keyboards: Vec<Bus>,
    tickets: Ticket,
    hooked: Shelf<Hooked>,
    raw: Shelf<usize>,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            tallies: Default::default(),
            keyboards: Vec::new(),
            tickets: 0,
            hooked: Shelf::new(),
            raw: Shelf::new(),
        }
    }
}

impl Record {
    /// The hook saw a stroke. Gives its ticket and whether its keyboard is
    /// known already.
    pub fn hook(&mut self, at: Micros, step: usize, stroke: Stroke) -> (Ticket, bool) {
        self.forget(at);
        self.tickets += 1;
        let hooked = Hooked {
            ticket: self.tickets,
            step,
        };
        self.count(step, |t| t.strokes += 1);
        if let Some((raw_at, keyboard)) = self.raw.take(stroke) {
            self.met(hooked, at, raw_at, keyboard);
            return (hooked.ticket, true);
        }
        if let Some(lost) = self.hooked.put(at, stroke, hooked) {
            self.count(lost.step, |t| t.never += 1);
        }
        (hooked.ticket, false)
    }

    /// Raw Input told about a stroke. Gives the ticket of the hook, if the
    /// hook saw it before.
    pub fn raw(&mut self, at: Micros, stroke: Stroke, keyboard: usize) -> Option<Ticket> {
        self.forget(at);
        let Some((hook_at, hooked)) = self.hooked.take(stroke) else {
            self.raw.put(at, stroke, keyboard);
            return None;
        };
        self.met(hooked, hook_at, at, keyboard);
        Some(hooked.ticket)
    }

    /// The PC was late, so a key of this step was not held back and says
    /// nothing. It is counted here instead of among the strokes.
    pub fn not_held(&mut self, step: usize) {
        self.count(step, |t| t.not_held += 1);
    }

    /// Overwrites strokes that are too old to be matched. Called with every
    /// stroke and ten times a second.
    pub fn forget(&mut self, now: Micros) {
        let tallies = &mut self.tallies;
        self.hooked.forget(now, |lost: Hooked| {
            if let Some(tally) = tallies.get_mut(lost.step) {
                tally.never += 1;
            }
        });
        self.raw.forget(now, |_| {});
    }

    fn met(&mut self, hooked: Hooked, hook_at: Micros, raw_at: Micros, keyboard: usize) {
        self.count(hooked.step, |t| t.met(hook_at, raw_at, keyboard));
    }

    fn count(&mut self, step: usize, f: impl FnOnce(&mut Tally)) {
        if let Some(tally) = self.tallies.get_mut(step) {
            f(tally);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::shelf::TOO_OLD;

    fn key(scan: u32) -> Stroke {
        Stroke::from_hook(scan, false, true).unwrap()
    }

    #[test]
    fn the_raw_view_finds_the_hook_in_order() {
        let mut r = Record::default();
        assert_eq!(r.hook(1_000, 0, key(5)), (1, false));
        assert_eq!(r.hook(1_100, 0, key(6)), (2, false));
        assert_eq!(r.raw(1_400, key(6), 1), Some(2));
        assert_eq!(r.raw(1_500, key(5), 0), Some(1));
        assert_eq!(r.tallies[0].known_within(500), 2);
        assert_eq!(r.tallies[0].by_keyboard, [1, 1, 0, 0]);
    }

    #[test]
    fn raw_input_may_be_first() {
        let mut r = Record::default();
        assert_eq!(r.raw(900, key(5), 0), None);
        assert_eq!(r.hook(1_000, 1, key(5)), (1, true));
        assert_eq!(r.tallies[1].known_within(0), 1);
    }

    #[test]
    fn a_stroke_without_its_other_view_is_counted_as_never() {
        let mut r = Record::default();
        r.hook(0, 1, key(5));
        assert_eq!(r.raw(TOO_OLD + 1, key(5), 0), None);
        assert_eq!(
            (r.tallies[1].never, r.tallies[1].delays.iter().sum()),
            (1, 0)
        );
    }

    #[test]
    fn a_bus_is_all_that_is_kept_of_a_name() {
        let cases = [
            (r"\\?\HID#VID_1234&PID_5678&MI_00#7&1&0&0#{884b}", Bus::Usb),
            (r"\\?\ACPI#PNP0303#4&1&0#{884b}", Bus::BuiltIn),
            (
                r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}&Dev_VID&02#8",
                Bus::Bluetooth,
            ),
            (r"\\?\Root#RDP_KBD#0000#{884b}", Bus::Remote),
            ("", Bus::Other),
        ];
        for (name, bus) in cases {
            assert_eq!(Bus::of(name), bus, "{name}");
        }
    }
}
