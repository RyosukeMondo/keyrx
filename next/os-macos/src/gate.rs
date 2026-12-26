//! What the tap does with a key: one look, no waiting, no rule.
//!
//! While a keyboard is taken, every key a person presses is stopped and handed
//! to the loop. The release of a key that was passed on is passed on, and the
//! release of one that was stopped is stopped, whatever changes in between: so
//! no other program is left with half a stroke.

use std::collections::VecDeque;

use keyrx_engine::Micros;

use crate::events::{Kind, Raw, What};
use crate::keys::{Meaning, Place, FN_IS_DOWN};
use crate::roster::Slot;

/// The loop fetches keys at once. If one waits for this long, the loop hangs,
/// and the keys belong to the person again (safety layer 3a).
pub const LOOP_IS_LATE: Micros = 1_000_000;

/// What the loop gets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke {
    pub at: Micros,
    pub from: Slot,
    pub place: Place,
    pub down: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Pass,
    Stop,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Around {
    /// The modifiers that the programs know to be down without keyrx.
    pub passing: u64,
    pub layout: i64,
}

/// A key that is down, and where its press went.
#[derive(Clone, Copy, Debug)]
struct Held {
    /// `None`: pressed before keyrx looked, so nobody knows on which keyboard.
    from: Option<Slot>,
    place: Place,
    went: Verdict,
}

#[derive(Debug, Default)]
pub struct Gate {
    /// The keyboards whose keys go to the loop.
    taken: Vec<Slot>,
    down: Vec<Held>,
    fn_is_down: bool,
    /// Of the keyboard used last.
    layout: i64,
    /// The loop was late, so the keys pass.
    gave_up: bool,
    queue: VecDeque<Stroke>,
}

impl Gate {
    /// `down`: what is held at this moment. The other programs saw it pressed,
    /// so they get its release, too.
    pub fn take(&mut self, slot: Slot, down: impl IntoIterator<Item = Place>) {
        for place in down {
            if self.down.iter().all(|held| held.place != place) {
                self.down.push(Held {
                    from: None,
                    place,
                    went: Verdict::Pass,
                });
            }
        }
        if !self.taken.contains(&slot) {
            self.taken.push(slot);
        }
    }

    /// Its keys pass from now on. Returns what was not fetched yet.
    pub fn let_go(&mut self, slot: Slot) -> Vec<Stroke> {
        self.taken.retain(|s| *s != slot);
        let (its, others) = self.queue.drain(..).partition(|s| s.from == slot);
        self.queue = others;
        let its: VecDeque<Stroke> = its;
        its.into()
    }

    /// The keyboard is gone, with whatever was down on it.
    pub fn unplugged(&mut self, slot: Slot) {
        self.let_go(slot);
        self.down.retain(|held| held.from != Some(slot));
    }

    /// Releases may have been missed: nothing is known any more.
    pub fn forget(&mut self) {
        *self = Self {
            layout: self.layout,
            ..Self::default()
        };
    }

    #[must_use]
    pub fn is_taken(&self) -> bool {
        !self.taken.is_empty()
    }

    /// Whether a key of this keyboard is down.
    #[must_use]
    pub fn holds_of(&self, slot: Slot) -> bool {
        self.down.iter().any(|held| held.from == Some(slot))
    }

    #[must_use]
    pub fn has(&self, slot: Slot) -> bool {
        self.taken.contains(&slot)
    }

    /// Whether it let go by itself, because the loop was late.
    #[must_use]
    pub const fn gave_up(&self) -> bool {
        self.gave_up
    }

    /// Whether the tap has nothing left to do. If the gate gave up, the host
    /// has to hear of it first: it still believes that it has the keyboards.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        !self.gave_up
            && self.taken.is_empty()
            && self.down.iter().all(|held| held.went == Verdict::Pass)
    }

    #[must_use]
    pub fn has_strokes(&self) -> bool {
        !self.queue.is_empty()
    }

    pub fn fetch(&mut self) -> Vec<Stroke> {
        self.queue.drain(..).collect()
    }

    /// What an event of keyrx has to say besides its key.
    #[must_use]
    pub fn around(&self) -> Around {
        Around {
            passing: self.passing(),
            layout: self.layout,
        }
    }

    #[must_use]
    pub fn passing(&self) -> u64 {
        let passed = self.down.iter().filter(|held| held.went == Verdict::Pass);
        let flags = passed.filter_map(|held| held.place.modifier());
        let fn_key = if self.fn_is_down { FN_IS_DOWN } else { 0 };
        flags.fold(fn_key, |all, one| all | one)
    }

    /// A key moved on this keyboard.
    pub fn see(&mut self, from: Slot, meaning: Meaning, raw: &Raw, at: Micros) -> Verdict {
        if raw.by_program {
            return Verdict::Pass;
        }
        self.fn_is_down = raw.fn_key().unwrap_or(self.fn_is_down);
        let Some((place, kind)) = raw.read(meaning) else {
            return Verdict::Pass;
        };
        self.layout = raw.layout;
        let oldest = self.queue.front().map(|stroke| stroke.at);
        if oldest.is_some_and(|oldest| at > oldest + LOOP_IS_LATE) {
            self.taken.clear();
            self.queue.clear();
            self.gave_up = true;
        }
        if matches!(raw.what, What::Modifier { .. }) {
            return self.modifier(from, place, kind, at);
        }
        match kind {
            Kind::Down => self.down(from, place, at),
            // keyrx repeats what it sent, by itself.
            Kind::Again => match self.find_anywhere(from, place) {
                Some(held) => held.went,
                None => self.down(from, place, at),
            },
            Kind::Up => self.up(from, place, at),
        }
    }

    fn verdict(&self, from: Slot) -> Verdict {
        if self.taken.contains(&from) {
            Verdict::Stop
        } else {
            Verdict::Pass
        }
    }

    fn say(&mut self, at: Micros, from: Slot, place: Place, down: bool) {
        if self.taken.contains(&from) {
            self.queue.push_back(Stroke {
                at,
                from,
                place,
                down,
            });
        }
    }

    /// The same key can be down on two keyboards.
    fn find(&self, from: Slot, place: Place) -> Option<Held> {
        let of = |who| move |held: &&Held| held.place == place && held.from == who;
        let known = self.down.iter().find(of(Some(from)));
        known.or_else(|| self.down.iter().find(of(None))).copied()
    }

    /// Where a release belongs. A keyboard gets its own number a moment after
    /// its first key, so the press may be under another one.
    fn find_anywhere(&self, from: Slot, place: Place) -> Option<Held> {
        let same = |held: &&Held| held.place == place;
        let found = self.find(from, place);
        found.or_else(|| self.down.iter().find(same).copied())
    }

    /// The flags of an event are those of all keyboards together, and of keys
    /// that programs hold. So "up" is true for every keyboard, and "down" may
    /// only mean that somebody else still holds the same key.
    fn modifier(&mut self, from: Slot, place: Place, kind: Kind, at: Micros) -> Verdict {
        if kind != Kind::Up {
            return if self.find(from, place).is_some() {
                self.up(from, place, at)
            } else {
                self.down(from, place, at)
            };
        }
        let mut verdict = self.up(from, place, at);
        while self.find_anywhere(from, place).is_some() {
            // If a program saw one of the presses, it needs the release.
            if self.up(from, place, at) == Verdict::Pass {
                verdict = Verdict::Pass;
            }
        }
        verdict
    }

    fn remove(&mut self, held: &Held) {
        let is_it = |one: &Held| (one.from, one.place) == (held.from, held.place);
        self.down.retain(|one| !is_it(one));
    }

    fn down(&mut self, from: Slot, place: Place, at: Micros) -> Verdict {
        // Its release was missed.
        if self.find(from, place).is_some() {
            self.up(from, place, at);
        }
        let went = self.verdict(from);
        self.down.push(Held {
            from: Some(from),
            place,
            went,
        });
        self.say(at, from, place, true);
        went
    }

    fn up(&mut self, from: Slot, place: Place, at: Micros) -> Verdict {
        let Some(held) = self.find_anywhere(from, place) else {
            return Verdict::Pass;
        };
        self.remove(&held);
        if held.went == Verdict::Stop {
            self.say(at, held.from.unwrap_or(from), place, false);
        }
        held.went
    }
}

#[cfg(test)]
mod tests;
