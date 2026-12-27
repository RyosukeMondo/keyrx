//! Keys that went past the hook.
//!
//! Windows waits only for a while for all hooks together. Then the programs get
//! the key, whatever a hook says, and keyrx hears of it later or never. Raw Input
//! tells of exactly the keys that no hook stopped, with the same time (seen in
//! Windows 11, `docs/rebuild/29-windows-host.md`). It comes too late to decide
//! anything, but what it says is a fact: the programs have this event.

use keyrx_engine::Micros;

use super::{Gate, Held, Verdict};
use crate::keys::{Place, Raw};
use crate::roster::Slot;

/// The times of the last press, or repeat, and of the last release of a key that
/// the programs got.
#[derive(Clone, Copy, Debug)]
pub(super) struct Past {
    place: Place,
    down: Option<u32>,
    up: Option<u32>,
}

/// Whether `time` is not before `other`. The clock of Windows begins again at 0
/// after 49 days.
fn is_since(time: u32, other: u32) -> bool {
    time.wrapping_sub(other) <= u32::MAX / 2
}

impl Gate {
    /// The programs got this event of a keyboard. For a key that the gate let
    /// pass this is no news. Returns whether it was.
    pub fn went_by(&mut self, from: Slot, raw: &Raw, at: Micros) -> bool {
        let place = raw.place();
        let known = self.past.iter().position(|past| past.place == place);
        let mut past = known.map_or(
            Past {
                place,
                down: None,
                up: None,
            },
            |known| self.past.swap_remove(known),
        );
        let last = if raw.down {
            &mut past.down
        } else {
            &mut past.up
        };
        *last = Some(raw.time);
        self.past.push(past);
        let open = self.down.len();
        if raw.down {
            let is_it = |held: &Held| held.place == place && held.time == raw.time;
            let mut stopped = self.down.iter().filter(|held| held.went == Verdict::Stop);
            let is_news = stopped.any(is_it);
            if is_news {
                self.went_past(from, raw, at);
            }
            return is_news;
        }
        self.is_over(from, raw.place(), raw.time, at);
        self.down.len() != open
    }

    /// Whether the programs are known to have this press, before a hook was asked.
    #[must_use]
    pub fn is_past(&self, raw: &Raw) -> bool {
        let place = raw.place();
        let mut past = self.past.iter();
        past.any(|past| past.place == place && past.down == Some(raw.time))
    }

    /// Windows did not wait for the hook, so the programs saw this press, whatever
    /// the hook says now. It is theirs until its release, and if the loop has the
    /// key, that is over.
    pub(super) fn went_past(&mut self, from: Slot, raw: &Raw, at: Micros) -> Verdict {
        let place = raw.place();
        self.end(place, at);
        if self.find(from, place).is_none() && !raw.has_no_release() {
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
        let past = self.past.iter().find(|past| past.place == place);
        // One of the same moment is of the stroke before.
        let up = past.and_then(|past| past.up);
        if let Some(up) = up.filter(|up| *up != raw.time && is_since(*up, raw.time)) {
            self.is_over(from, place, up, at);
        }
    }

    /// The key went up at `time`. A press that is newer goes on.
    fn is_over(&mut self, from: Slot, place: Place, time: u32, at: Micros) {
        self.up_if(from, place, at, |held| is_since(time, held.time));
    }
}
