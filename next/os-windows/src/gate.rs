//! What the hook does with a key: one look, no waiting, no rule.
//!
//! While the keyboard is taken, every key a person presses is stopped and
//! handed to the loop. The release of a key that was passed on is passed on,
//! and the release of one that was stopped is stopped, whatever changes in
//! between: so no other program is left with half a stroke.

use std::collections::VecDeque;

use keyrx_engine::Micros;

use crate::keys::{Place, Raw};
use crate::roster::Slot;

/// A keyboard repeats a key first after at most a second, then faster. If it
/// comes later than this, its release was missed and it is a new press.
const REPEATS_WITHIN: Micros = 2_500_000;

/// For keys without a release a slow repeat looks like a second stroke.
const TAP_REPEATS_WITHIN: Micros = 100_000;

/// The loop fetches keys at once. If one waits for this long, the loop hangs,
/// and the keys belong to the person again (safety layer 3a).
pub const LOOP_IS_LATE: Micros = 1_000_000;

/// What the loop gets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke {
    pub at: Micros,
    pub from: Slot,
    pub place: Place,
    pub kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Down,
    Up,
    /// The keyboard repeats this key, which is down.
    Again,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Pass,
    Stop,
}

/// A key that is down, when it was seen last, and where its press went.
#[derive(Clone, Copy, Debug)]
struct Held {
    /// `None`: pressed before keyrx looked, so nobody knows on which keyboard.
    from: Option<Slot>,
    place: Place,
    at: Micros,
    went: Verdict,
}

/// What the loop sends at this moment, if Windows makes up other keys for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sending {
    /// `RAlt`: a left Ctrl comes with it on some layouts.
    pub alt: bool,
    /// The number pad: with `NumLock`, Shift goes up around such a key.
    pub pad: bool,
}

#[derive(Debug, Default)]
pub struct Gate {
    /// The keyboards whose keys go to the loop.
    taken: Vec<Slot>,
    /// Keys that are down.
    down: Vec<Held>,
    /// The last key without a release.
    tapped: Option<(Slot, Place, Micros)>,
    /// The loop was late, so the keys pass.
    gave_up: bool,
    pub sending: Sending,
    /// A made-up release of Shift passed, so its press has to pass, too.
    shift_is_lifted: bool,
    queue: VecDeque<Stroke>,
}

impl Gate {
    /// `down`: what is held at this moment. The other programs saw it pressed,
    /// so they get its release, too.
    pub fn take(&mut self, slot: Slot, down: impl IntoIterator<Item = Place>, at: Micros) {
        for place in down {
            if self.down.iter().all(|held| held.place != place) {
                let went = Verdict::Pass;
                let from = None;
                self.down.push(Held {
                    from,
                    place,
                    at,
                    went,
                });
            }
        }
        if !self.taken.contains(&slot) {
            self.taken.push(slot);
        }
        self.gave_up = false;
    }

    /// Its keys pass from now on. What was not fetched is lost, as in a kernel.
    pub fn let_go(&mut self, slot: Slot) {
        self.taken.retain(|s| *s != slot);
        self.queue.retain(|stroke| stroke.from != slot);
    }

    pub fn let_go_of_all(&mut self) {
        self.taken.clear();
        self.queue.clear();
    }

    /// The keyboard is gone, with whatever was down on it.
    pub fn unplugged(&mut self, slot: Slot) {
        self.let_go(slot);
        self.down.retain(|held| held.from != Some(slot));
    }

    /// Releases may have been missed: nothing is known any more.
    pub fn forget(&mut self) {
        self.let_go_of_all();
        self.down.clear();
        self.tapped = None;
        self.gave_up = false;
    }

    #[must_use]
    pub fn is_taken(&self) -> bool {
        !self.taken.is_empty()
    }

    /// Whether it let go by itself, because the loop was late.
    #[must_use]
    pub fn gave_up(&self) -> bool {
        self.gave_up
    }

    /// Whether the hook has nothing left to do.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.taken.is_empty() && self.down.iter().all(|held| held.went == Verdict::Pass)
    }

    #[must_use]
    pub fn has_strokes(&self) -> bool {
        !self.queue.is_empty()
    }

    /// The next strokes. One that repeats comes alone, so that everything
    /// before it was sent when the loop handles it.
    pub fn fetch(&mut self) -> Vec<Stroke> {
        let first = self.queue.iter().position(|s| s.kind == Kind::Again);
        let end = first.map_or(self.queue.len(), |at| at.max(1));
        self.queue.drain(..end).collect()
    }

    /// Everything before this time was fetched.
    #[must_use]
    pub fn oldest(&self) -> Option<Micros> {
        self.queue.front().map(|s| s.at)
    }

    /// A key moved on this keyboard.
    pub fn see(&mut self, from: Slot, raw: &Raw, at: Micros) -> Verdict {
        if raw.injected {
            return Verdict::Pass;
        }
        if raw.is_made_up() {
            return self.made_up(from, raw);
        }
        if self.oldest().is_some_and(|old| at > old + LOOP_IS_LATE) {
            self.let_go_of_all();
            self.gave_up = true;
        }
        let place = raw.place();
        // One key can come both ways, by which Shift is down. If its press was
        // an ordinary one, this is its repeat or its release.
        let held = self.find(from, place).and_then(|held| self.down.get(held));
        let since = held.map(|held| at.saturating_sub(held.at));
        match (raw.down, raw.has_no_release(), since) {
            (true, true, Some(since)) if since < REPEATS_WITHIN => self.down(from, place, at),
            (true, true, _) => {
                self.up(from, place, at);
                self.tap(from, place, at)
            }
            // Only its press counts.
            (false, true, None) => self.verdict(from),
            (true, false, _) => self.down(from, place, at),
            (false, _, _) => self.up(from, place, at),
        }
    }

    /// It belongs to a key that is stopped, or to one that is being sent.
    fn made_up(&mut self, from: Slot, raw: &Raw) -> Verdict {
        let passes = if raw.is_shift() {
            self.sending.pad || self.shift_is_lifted
        } else {
            self.sending.alt
        };
        if raw.is_shift() && passes {
            self.shift_is_lifted = !raw.down;
        }
        if passes {
            Verdict::Pass
        } else {
            self.verdict(from)
        }
    }

    fn verdict(&self, from: Slot) -> Verdict {
        if self.taken.contains(&from) {
            Verdict::Stop
        } else {
            Verdict::Pass
        }
    }

    fn say(&mut self, at: Micros, from: Slot, place: Place, kind: Kind) {
        if self.taken.contains(&from) {
            self.queue.push_back(Stroke {
                at,
                from,
                place,
                kind,
            });
        }
    }

    /// The same key can be down on two keyboards.
    fn find(&self, from: Slot, place: Place) -> Option<usize> {
        let of = |who| move |held: &Held| held.place == place && held.from == who;
        let mut down = self.down.iter();
        let known = down.position(of(Some(from)));
        known.or_else(|| self.down.iter().position(of(None)))
    }

    fn down(&mut self, from: Slot, place: Place, at: Micros) -> Verdict {
        let known = self.find(from, place);
        if let Some(held) = known.and_then(|known| self.down.get_mut(known)) {
            let before = std::mem::replace(&mut held.at, at);
            let went = held.went;
            if at.saturating_sub(before) < REPEATS_WITHIN {
                if went == Verdict::Stop {
                    self.say(at, from, place, Kind::Again);
                }
                return went;
            }
            self.up(from, place, at);
        }
        let went = self.verdict(from);
        let new = Held {
            from: Some(from),
            place,
            at,
            went,
        };
        self.down.push(new);
        self.say(at, from, place, Kind::Down);
        went
    }

    fn up(&mut self, from: Slot, place: Place, at: Micros) -> Verdict {
        let known = self.find(from, place);
        let went = known.map(|known| self.down.swap_remove(known).went);
        if went == Some(Verdict::Stop) {
            self.say(at, from, place, Kind::Up);
        }
        went.unwrap_or(Verdict::Pass)
    }

    /// A key without a release: pressed and released at once.
    fn tap(&mut self, from: Slot, place: Place, at: Micros) -> Verdict {
        let last = self.tapped.replace((from, place, at));
        let same = |(f, p, t)| (f, p) == (from, place) && at.saturating_sub(t) < TAP_REPEATS_WITHIN;
        if !last.is_some_and(same) {
            self.say(at, from, place, Kind::Down);
            self.say(at, from, place, Kind::Up);
        }
        self.verdict(from)
    }
}

#[cfg(test)]
mod tests;
