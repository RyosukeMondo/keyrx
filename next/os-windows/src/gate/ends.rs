//! How a press ends.

use keyrx_engine::Micros;

use super::{Gate, Held, Kind, Verdict};
use crate::keys::Place;
use crate::roster::Slot;

impl Gate {
    /// Whether some press of this key is not over, wherever it went.
    #[must_use]
    pub fn is_down(&self, place: Place) -> bool {
        self.down.iter().any(|held| held.place == place)
    }

    /// Ends every press of this key that was stopped: nothing will tell its
    /// release.
    pub fn end(&mut self, place: Place, at: Micros) {
        let lost = |held: &mut Held| held.place == place && held.went == Verdict::Stop;
        let lost: Vec<Held> = self.down.extract_if(.., lost).collect();
        for held in lost {
            self.say(at, held.to, place, Kind::Up);
        }
    }

    /// A release ends the press of its own keyboard. Where that is not sure, it
    /// ends every press of this key: one that ends too early begins again with
    /// its next repeat, but one that nobody ends stays for ever.
    pub(super) fn up(&mut self, from: Slot, place: Place, at: Micros) -> Verdict {
        self.up_if(from, place, at, |_| true)
    }

    /// The same, but only of presses that `fits` agrees to.
    pub(super) fn up_if(
        &mut self,
        from: Slot,
        place: Place,
        at: Micros,
        fits: impl Fn(&Held) -> bool,
    ) -> Verdict {
        let is_it = |held: &Held| held.place == place && fits(held);
        let own = |held: &Held| is_it(held) && held.to == from;
        let is_sure = self.down.iter().any(own);
        let ends = |held: &mut Held| if is_sure { own(held) } else { is_it(held) };
        let ended: Vec<Held> = self.down.extract_if(.., ends).collect();
        let mut went = None;
        for held in ended {
            if held.went == Verdict::Stop {
                self.say(at, held.to, place, Kind::Up);
                went = went.or(Some(Verdict::Stop));
            } else {
                went = Some(Verdict::Pass);
            }
        }
        went.unwrap_or(Verdict::Pass)
    }
}
