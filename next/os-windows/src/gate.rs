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

mod made_up;
use made_up::Lift;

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
    /// Where its press was counted, and so its release, too.
    to: Slot,
    /// Whether only that keyboard can release it. A press is anybody's if it
    /// came before keyrx looked, or if the list of keyboards changed since:
    /// then the same hand can release it on a keyboard with another number.
    only_there: bool,
    place: Place,
    at: Micros,
    went: Verdict,
}

#[derive(Debug, Default)]
pub struct Gate {
    /// The keyboards whose keys go to the loop.
    taken: Vec<Slot>,
    /// Given back, but older keys of them are still to be sent, so new ones wait
    /// behind those.
    closing: Vec<Slot>,
    /// The keyboard that stands for all without a mark.
    rest: Option<Slot>,
    /// Keys that are down.
    down: Vec<Held>,
    /// The last key without a release.
    tapped: Option<(Slot, Place, Micros)>,
    /// The loop was late, so the keys pass.
    gave_up: bool,
    /// The loop sends `RAlt` at this moment: a left Ctrl comes with it on some
    /// layouts.
    pub sends_alt: bool,
    /// Keys of the number pad whose release the loop sends at this moment. Beside
    /// a Shift of the hand Windows makes that release anew, and it says no more
    /// that a program sent it. One of the hand that comes first may take its
    /// place: both say the same.
    pub sends_up: Vec<Place>,
    /// Of the left and the right Shift.
    lifts: [Option<Lift>; 2],
    /// When a key of the number pad went up last, whoever sent it.
    pad_went_up: Option<Micros>,
    queue: VecDeque<Stroke>,
}

impl Gate {
    /// `down`: what is held at this moment. The other programs saw it pressed,
    /// so they get its release, too.
    pub fn take(&mut self, slot: Slot, down: impl IntoIterator<Item = Place>, at: Micros) {
        for place in down {
            if self.down.iter().all(|held| held.place != place) {
                let went = Verdict::Pass;
                self.down.push(Held {
                    to: slot,
                    only_there: false,
                    place,
                    at,
                    went,
                });
            }
        }
        self.closing.retain(|s| *s != slot);
        if !self.taken.contains(&slot) {
            self.taken.push(slot);
        }
        self.gave_up = false;
    }

    /// Its keys pass as soon as [`Gate::closes`] says so. Returns the strokes that
    /// were not fetched: the hook stopped them, so nobody else got them.
    #[must_use]
    pub fn let_go(&mut self, slot: Slot) -> Vec<Stroke> {
        if self.taken.contains(&slot) {
            self.closing.push(slot);
        }
        self.taken.retain(|s| *s != slot);
        let (its, others) = self.queue.drain(..).partition(|stroke| stroke.from == slot);
        self.queue = others;
        Vec::from(its)
    }

    /// What came since [`Gate::let_go`], to be sent as it is. `None`: nothing
    /// did, and from this moment on every key passes. Of `sent`, the keys that
    /// were sent down in this way, the programs get the real release then.
    pub fn closes(&mut self, sent: &[Place]) -> Option<Vec<Stroke>> {
        let is_closing = |stroke: &Stroke| self.closing.contains(&stroke.from);
        let (came, others) = self.queue.drain(..).partition(is_closing);
        self.queue = others;
        let came = Vec::from(came);
        if !came.is_empty() {
            return Some(came);
        }
        for held in &mut self.down {
            if self.closing.contains(&held.to) && sent.contains(&held.place) {
                held.went = Verdict::Pass;
            }
        }
        self.closing.clear();
        None
    }

    pub fn let_go_of_all(&mut self) {
        self.taken.clear();
        self.closing.clear();
        self.queue.clear();
    }

    /// The list of keyboards changed. `gone` are no more, or have another number
    /// now; `rest` stands for all that no driver marks.
    pub fn list_changed(&mut self, gone: &[Slot], rest: Slot) {
        self.rest = Some(rest);
        self.taken.retain(|slot| !gone.contains(slot));
        self.closing.retain(|slot| !gone.contains(slot));
        self.queue.retain(|stroke| !gone.contains(&stroke.from));
        // The host ends what they held. Of a press that passed, the other
        // programs still have to see the release.
        let lost = |held: &Held| held.went == Verdict::Stop && gone.contains(&held.to);
        self.down.retain(|held| !lost(held));
        for held in &mut self.down {
            held.only_there = false;
        }
    }

    /// Releases may have been missed: nothing is known any more.
    pub fn forget(&mut self) {
        self.let_go_of_all();
        self.is_blind();
        self.gave_up = false;
    }

    /// Keys move that it does not see, so what it knows of them is no longer true.
    pub fn is_blind(&mut self) {
        self.down.clear();
        self.tapped = None;
        self.lifts = [None; 2];
        self.pad_went_up = None;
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
        let is_free = self.taken.is_empty() && self.closing.is_empty();
        is_free && self.down.iter().all(|held| held.went == Verdict::Pass)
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
        if !raw.down && raw.place().is_on_the_pad() {
            self.pad_went_up = Some(at);
            if let Some(ours) = self.sends_up.iter().position(|p| *p == raw.place()) {
                self.sends_up.swap_remove(ours);
                return Verdict::Pass;
            }
        }
        if raw.late && raw.down && !raw.injected && !raw.is_made_up() {
            return self.went_past(from, raw, at);
        }
        if let Some(verdict) = self.shift_of_windows(from, raw, at) {
            return verdict;
        }
        if raw.injected {
            return Verdict::Pass;
        }
        if raw.is_made_up() {
            return self.made_up_ctrl(from, raw);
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

    /// Whether a press of this key would be stopped, so that its release is
    /// needed.
    #[must_use]
    pub fn stops(&self, from: Slot, place: Place) -> bool {
        let open = self.find(from, place).and_then(|held| self.down.get(held));
        open.map_or(self.verdict(from), |held| held.went) == Verdict::Stop
    }

    /// Whether a press of this key was stopped and is not over.
    #[must_use]
    pub fn holds(&self, place: Place) -> bool {
        let mut down = self.down.iter();
        down.any(|held| held.place == place && held.went == Verdict::Stop)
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

    /// Windows did not wait for the hook, so the programs saw this press, whatever
    /// the hook says now. It is theirs until its release, and if the loop has the
    /// key, that is over.
    fn went_past(&mut self, from: Slot, raw: &Raw, at: Micros) -> Verdict {
        let place = raw.place();
        self.end(place, at);
        if self.find(from, place).is_none() && !raw.has_no_release() {
            self.down.push(Held {
                to: from,
                only_there: true,
                place,
                at,
                went: Verdict::Pass,
            });
        }
        Verdict::Pass
    }

    fn verdict(&self, from: Slot) -> Verdict {
        if self.stops_all_of(from) {
            Verdict::Stop
        } else {
            Verdict::Pass
        }
    }

    fn stops_all_of(&self, slot: Slot) -> bool {
        self.taken.contains(&slot) || self.closing.contains(&slot)
    }

    fn say(&mut self, at: Micros, from: Slot, place: Place, kind: Kind) {
        if self.stops_all_of(from) {
            self.queue.push_back(Stroke {
                at,
                from,
                place,
                kind,
            });
        }
    }

    /// The open press that this key event belongs to. The same key can be down
    /// on two keyboards, but only two that a driver marks are surely two.
    fn find(&self, from: Slot, place: Place) -> Option<usize> {
        let of = |fits: &dyn Fn(&Held) -> bool| {
            let mut down = self.down.iter();
            down.position(|held| held.place == place && fits(held))
        };
        let is_rest = |slot| Some(slot) == self.rest;
        of(&|held| held.to == from)
            .or_else(|| of(&|held| !held.only_there))
            .or_else(|| of(&|held| is_rest(from) || is_rest(held.to)))
    }

    fn down(&mut self, from: Slot, place: Place, at: Micros) -> Verdict {
        let known = self.find(from, place);
        if let Some(held) = known.and_then(|known| self.down.get_mut(known)) {
            let before = std::mem::replace(&mut held.at, at);
            let (went, to) = (held.went, held.to);
            // The other programs hold it, so they need its release, however
            // late it goes down again.
            if went == Verdict::Pass {
                return went;
            }
            if at.saturating_sub(before) < REPEATS_WITHIN {
                self.say(at, to, place, Kind::Again);
                return went;
            }
            self.up(from, place, at);
        }
        let went = self.verdict(from);
        let new = Held {
            to: from,
            only_there: true,
            place,
            at,
            went,
        };
        self.down.push(new);
        self.say(at, from, place, Kind::Down);
        went
    }

    /// A release ends the press of its own keyboard. Where that is not sure, it
    /// ends every press of this key: one that ends too early begins again with
    /// its next repeat, but one that nobody ends stays for ever.
    fn up(&mut self, from: Slot, place: Place, at: Micros) -> Verdict {
        let is_it = |held: &Held| held.place == place;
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
