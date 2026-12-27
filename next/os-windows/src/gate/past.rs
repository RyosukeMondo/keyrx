//! Keys that went past the hook.
//!
//! Windows waits only for a while for all hooks together. Then the programs get
//! the key, whatever a hook says, and keyrx hears of it later or never. Raw Input
//! tells of exactly the keys that no hook stopped, with the same time (seen in
//! Windows 11, `docs/rebuild/29-windows-host.md`). It comes too late to decide
//! anything, but what it says is a fact: the programs have this event.

use keyrx_engine::Micros;

use super::{Gate, Held, Kind, Verdict};
use crate::keys::{Place, Raw};
use crate::roster::Slot;

/// What is remembered of a release is good for this long. The clock of Windows
/// begins again at 0 after 49 days, so later an old one would look like a new one.
const COUNTS_FOR: Micros = 3_600_000_000;

/// The last times of one key of one keyboard. A release can come both ways, from
/// the hook and from Raw Input, and must count once: the second one would end the
/// press of another keyboard.
#[derive(Clone, Copy, Debug)]
pub(super) struct Past {
    from: Slot,
    place: Place,
    /// The programs got this press, or repeat.
    down: Option<u32>,
    /// The programs got this release, and when keyrx was told.
    up: Option<(u32, Micros)>,
    /// The hook heard of this release.
    heard: Option<u32>,
}

impl Past {
    /// Whether this release ends a press of this keyboard that the programs got,
    /// and so nothing else.
    fn is_told(&self, release: u32) -> bool {
        let Some(down) = self.down.filter(|down| is_since(release, *down)) else {
            return false;
        };
        let ends = [self.heard, self.up.map(|(up, _)| up)];
        let ended = |up: &u32| *up != release && is_since(*up, down) && is_since(release, *up);
        !ends.iter().flatten().any(ended)
    }
}

impl Held {
    fn can_be_of(&self, from: Slot) -> bool {
        self.to == from || !self.only_there
    }
}

/// Whether `time` is not before `other`, on a clock that begins again at 0.
fn is_since(time: u32, other: u32) -> bool {
    time.wrapping_sub(other) <= u32::MAX / 2
}

impl Gate {
    /// The programs got this event of a keyboard. For a key that the gate let
    /// pass this is no news. Returns whether it was.
    pub fn went_by(&mut self, from: Slot, raw: &Raw, at: Micros) -> bool {
        let place = raw.place();
        if raw.down {
            self.past_of(from, place).down = Some(raw.time);
            let open = self.find(from, place).and_then(|held| self.down.get(held));
            let is_news =
                open.is_some_and(|held| held.went == Verdict::Stop && held.time == raw.time);
            if is_news {
                self.went_past(from, raw, at);
            }
            return is_news;
        }
        let past = self.past_of(from, place);
        let is_told = past.is_told(raw.time);
        past.up = Some((raw.time, at));
        if past.heard == Some(raw.time) {
            return false;
        }
        let open = self.down.len();
        self.up_if(from, place, at, |held| {
            is_since(raw.time, held.time) && (!is_told || held.can_be_of(from))
        });
        self.down.len() != open
    }

    fn past_of(&mut self, from: Slot, place: Place) -> &mut Past {
        let is_it = |past: &Past| (past.from, past.place) == (from, place);
        let last = self.past.iter().position(is_it);
        let past = last.map_or(
            Past {
                from,
                place,
                down: None,
                up: None,
                heard: None,
            },
            |last| self.past.swap_remove(last),
        );
        self.past.push_mut(past)
    }

    fn past(&self, from: Slot, place: Place) -> Option<&Past> {
        let mut past = self.past.iter();
        past.find(|past| (past.from, past.place) == (from, place))
    }

    /// Whether the programs are known to have this press, before a hook was asked.
    #[must_use]
    pub fn is_past(&self, from: Slot, raw: &Raw) -> bool {
        let past = self.past(from, raw.place());
        past.is_some_and(|past| past.down == Some(raw.time))
    }

    /// The hook hears of a release. If Raw Input told of it before, it is over
    /// already for everybody but this keyboard.
    pub(super) fn goes_up(&mut self, from: Slot, raw: &Raw, at: Micros) -> Verdict {
        let place = raw.place();
        let past = self.past_of(from, place);
        let is_told = past.is_told(raw.time);
        past.heard = Some(raw.time);
        if past.up.is_some_and(|(up, _)| up == raw.time) {
            return self.up_if(from, place, at, |held| held.to == from);
        }
        // The slot for all without a mark can be several keyboards.
        let is_told = is_told && self.rest != Some(from);
        self.up_if(from, place, at, |held| !is_told || held.can_be_of(from))
    }

    /// Windows did not wait for the hook, so the programs saw this press, whatever
    /// the hook says now. It is theirs until its release, and if the loop has the
    /// key of this keyboard, that is over.
    pub(super) fn went_past(&mut self, from: Slot, raw: &Raw, at: Micros) -> Verdict {
        let place = raw.place();
        while let Some(known) = self.find(from, place) {
            let Some(held) = self.down.get_mut(known) else {
                return Verdict::Pass;
            };
            if held.went == Verdict::Pass {
                // Perhaps it is the next stroke, and then only its release ends it.
                if held.to == from && is_since(raw.time, held.time) {
                    (held.time, held.at) = (raw.time, at);
                }
                return Verdict::Pass;
            }
            let held = self.down.remove(known);
            self.say(at, held.to, place, Kind::Up);
        }
        if !raw.has_no_release() {
            self.down.push(Held {
                to: from,
                only_there: true,
                place,
                at,
                time: raw.time,
                went: Verdict::Pass,
            });
        }
        Verdict::Pass
    }

    /// The hook heard of a press so late that its release was told before.
    pub(super) fn is_over_already(&mut self, from: Slot, raw: &Raw, at: Micros) {
        if !raw.down || raw.injected || raw.is_made_up() {
            return;
        }
        let place = raw.place();
        let up = self.past(from, place).and_then(|past| past.up);
        let up = up.filter(|(_, told)| at.saturating_sub(*told) < COUNTS_FOR);
        // One of the same moment is of the stroke before.
        if let Some((up, _)) = up.filter(|(up, _)| *up != raw.time && is_since(*up, raw.time)) {
            self.is_over(from, place, up, at);
        }
    }

    /// The key went up at `time`. A press that is newer goes on.
    fn is_over(&mut self, from: Slot, place: Place, time: u32, at: Micros) {
        self.up_if(from, place, at, |held| is_since(time, held.time));
    }
}

#[cfg(test)]
mod tests;
