//! What the hook does with a key: one look, no waiting, no rule.
//!
//! While the keyboard is taken, every key a person presses is stopped and
//! handed to the loop. The release of a key that was passed on is passed on,
//! and the release of one that was stopped is stopped, whatever changes in
//! between: so no other program is left with half a stroke.

use std::collections::VecDeque;

use keyrx_engine::Micros;

use crate::keys::{Place, Raw};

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
    pub place: Place,
    pub extra: usize,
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
    place: Place,
    at: Micros,
    went: Verdict,
}

#[derive(Debug, Default)]
pub struct Gate {
    taken: bool,
    /// Keys that are down.
    down: Vec<Held>,
    /// The last key without a release.
    tapped: Option<(Place, Micros)>,
    /// The loop was late, so the keys pass.
    gave_up: bool,
    /// `RAlt` is being sent: Windows makes up a left Ctrl for it.
    pub sending_alt: bool,
    queue: VecDeque<Stroke>,
}

impl Gate {
    /// `down`: what is held at this moment. The other programs saw it pressed,
    /// so they get its release, too.
    pub fn take(&mut self, down: impl IntoIterator<Item = Place>, at: Micros) {
        for place in down {
            if self.down.iter().all(|held| held.place != place) {
                let went = Verdict::Pass;
                self.down.push(Held { place, at, went });
            }
        }
        self.taken = true;
        self.gave_up = false;
    }

    /// Keys pass from now on. What was not fetched is lost, as in a kernel.
    pub fn let_go(&mut self) {
        self.taken = false;
        self.queue.clear();
    }

    /// Releases may have been missed: nothing is known any more.
    pub fn forget(&mut self) {
        self.let_go();
        self.down.clear();
        self.tapped = None;
        self.gave_up = false;
    }

    #[must_use]
    pub fn is_taken(&self) -> bool {
        self.taken
    }

    /// Whether it let go by itself, because the loop was late.
    #[must_use]
    pub fn gave_up(&self) -> bool {
        self.gave_up
    }

    /// Whether the hook has nothing left to do.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        !self.taken && self.down.iter().all(|held| held.went == Verdict::Pass)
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

    /// A key moved.
    pub fn see(&mut self, raw: &Raw, at: Micros) -> Verdict {
        if raw.injected {
            return Verdict::Pass;
        }
        if raw.is_made_up() {
            // It belongs to a key that is stopped, or to one that is sent.
            let stop = self.taken && !self.sending_alt;
            return if stop { Verdict::Stop } else { Verdict::Pass };
        }
        if self.oldest().is_some_and(|old| at > old + LOOP_IS_LATE) {
            self.let_go();
            self.gave_up = true;
        }
        let place = raw.place();
        match (raw.down, raw.has_no_release()) {
            (true, true) => self.tap(place, raw.extra, at),
            // Only its press counts.
            (false, true) => self.verdict(),
            (true, false) => self.down(place, raw.extra, at),
            (false, false) => self.up(place, raw.extra, at),
        }
    }

    fn verdict(&self) -> Verdict {
        if self.taken {
            Verdict::Stop
        } else {
            Verdict::Pass
        }
    }

    fn say(&mut self, at: Micros, place: Place, extra: usize, kind: Kind) {
        if self.taken {
            self.queue.push_back(Stroke {
                at,
                place,
                extra,
                kind,
            });
        }
    }

    fn down(&mut self, place: Place, extra: usize, at: Micros) -> Verdict {
        if let Some(held) = self.down.iter_mut().find(|held| held.place == place) {
            let before = std::mem::replace(&mut held.at, at);
            let went = held.went;
            if at.saturating_sub(before) < REPEATS_WITHIN {
                if went == Verdict::Stop {
                    self.say(at, place, extra, Kind::Again);
                }
                return went;
            }
            self.up(place, extra, at);
        }
        let went = self.verdict();
        self.down.push(Held { place, at, went });
        self.say(at, place, extra, Kind::Down);
        went
    }

    fn up(&mut self, place: Place, extra: usize, at: Micros) -> Verdict {
        let known = self.down.iter().position(|held| held.place == place);
        let went = known.map(|known| self.down.swap_remove(known).went);
        if went == Some(Verdict::Stop) {
            self.say(at, place, extra, Kind::Up);
        }
        went.unwrap_or(Verdict::Pass)
    }

    /// A key without a release: pressed and released at once.
    fn tap(&mut self, place: Place, extra: usize, at: Micros) -> Verdict {
        let last = self.tapped.replace((place, at));
        let repeats = |(p, t)| p == place && at.saturating_sub(t) < TAP_REPEATS_WITHIN;
        if !last.is_some_and(repeats) {
            self.say(at, place, extra, Kind::Down);
            self.say(at, place, extra, Kind::Up);
        }
        self.verdict()
    }
}

#[cfg(test)]
mod tests;
