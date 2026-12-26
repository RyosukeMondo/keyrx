//! Keys that Windows moves by itself: Shift around the number pad, and the left
//! Ctrl of `AltGr`. No hand moved them, but programs must see both halves of
//! such a stroke or none.

use keyrx_engine::Micros;

use super::{Gate, Verdict};
use crate::front::{OURS, OURS_ON_THE_PAD};
use crate::keys::{Place, Raw};
use crate::roster::Slot;

/// Windows let a Shift go up for a key of the number pad, and gives it back
/// later. It does not always say that it made up the press (seen in Windows 11,
/// `docs/rebuild/29-windows-host.md`), so the gate remembers that one is due.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lift {
    /// Whether the programs saw it go up. They see it come back then, too.
    went: Verdict,
    /// It came back. Rarely it does so twice, the second time at once.
    is_over: bool,
}

/// A press that does not say what it is comes at once after the release of a key
/// of the number pad. Later it is a hand.
const COMES_BACK_WITHIN: Micros = 50_000;

pub(super) const R_ALT: Place = Place(0xE038);

impl Gate {
    /// A Shift that Windows moves around a key of the number pad; `None`: it is
    /// another key, or somebody moves it.
    pub(super) fn shift_of_windows(
        &mut self,
        from: Slot,
        raw: &Raw,
        at: Micros,
    ) -> Option<Verdict> {
        let side = raw.shift_side()?;
        // The programs see it move only if they saw this Shift go down.
        let open = self.find(from, Place((raw.scan & 0xFF) as u16));
        let open = open.and_then(|held| self.down.get(held));
        let goes = open.map_or(self.verdict(from), |held| held.went);
        let made_up = !raw.injected && raw.is_made_up();
        let after_the_pad = self
            .pad_went_up
            .is_some_and(|up| at < up + COMES_BACK_WITHIN);
        let lift = self.lifts.get_mut(side)?;
        if !raw.down {
            // An ordinary release ends it all.
            let went = lift.filter(|lift| !lift.is_over);
            let went = went.map_or(goes, |lift| lift.went);
            let is_over = false;
            *lift = made_up.then_some(Lift { went, is_over });
            return made_up.then_some(went);
        }
        let by_keyrx = raw.injected && raw.extra == OURS;
        let is_due = |lift: &&mut Lift| {
            if made_up {
                !lift.is_over
            } else {
                after_the_pad && !by_keyrx
            }
        };
        if let Some(lift) = lift.as_mut().filter(is_due) {
            lift.is_over = true;
            return Some(lift.went);
        }
        (made_up || raw.injected && raw.extra == OURS_ON_THE_PAD).then_some(goes)
    }

    /// The left Ctrl of `AltGr` goes where that key goes.
    pub(super) fn made_up_ctrl(&self, from: Slot, raw: &Raw) -> Verdict {
        let open = self.find(from, R_ALT).and_then(|held| self.down.get(held));
        match open {
            _ if self.sends_alt => Verdict::Pass,
            Some(held) => held.went,
            None if raw.down => self.verdict(from),
            // Its press is not known: perhaps the programs saw it.
            None => Verdict::Pass,
        }
    }
}
