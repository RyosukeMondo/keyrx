//! Keys pressed together.
//!
//! A key that can begin a chord waits for the others, like a tap-hold key that
//! is not decided, and everything typed meanwhile waits behind it. The chord
//! is there as soon as all its keys are down and no longer one could still
//! follow. Otherwise the wait ends when its time is over, when one of the keys
//! is released, or when a key is pressed that does not fit. Then the longest
//! chord among the keys so far counts; if there is none, the first key is a key
//! of its own, pressed when it was pressed, and the next one may begin a chord.
//!
//! The first key of a chord that is released ends what the chord does.

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

use crate::keys::{Did, Down, KeyEvent, Missed, Switch};
use crate::step::{device_id, Step};
use crate::{Decision, Ended, Key, Micros, NoChord, Observer, Rule, RuleId};

/// Most chords that are named when a key did not begin one.
const MOST_TOLD: usize = 10;

impl<O: Observer> Step<'_, O> {
    /// The chords of this keyboard that apply now, with their ids.
    fn chords(&self, device: usize) -> impl Iterator<Item = (RuleId, &Rule)> {
        let block = self.engine.block(device);
        let chords = block.into_iter().flat_map(|b| b.chords());
        chords.filter(move |(_, rule)| self.engine.holds(device, &rule.when))
    }

    /// If `event` can begin a chord, it waits for the other keys: `true`.
    pub fn begins_chord(&mut self, event: KeyEvent) -> bool {
        let Switch { device, key } = event.switch;
        let Some(block) = self.engine.block(device) else {
            return false;
        };
        let within = block.chord_time();
        if within == 0 || !self.chords(device).any(|(_, r)| r.keys().any(|k| k == key)) {
            return false;
        }
        self.note(Decision::Gathers { key, within });
        self.keys().down.push(Down {
            switch: event.switch,
            order: event.order,
            rule: None,
            did: Did::Gathering {
                since: event.at,
                within,
            },
        });
        true
    }

    /// The keys that may form a chord, in the order they were pressed.
    fn gathered(&mut self, first: Switch) -> Vec<Key> {
        let waiting = self.keys().waiting.iter();
        let others = waiting.filter(|w| w.press && w.switch.device == first.device);
        core::iter::once(first.key)
            .chain(others.map(|w| w.switch.key))
            .collect()
    }

    /// `event` is the press of another key while `first` waits for a chord.
    pub fn gather(&mut self, event: KeyEvent, first: Switch, todo: &mut VecDeque<KeyEvent>) {
        let Switch { device, key } = event.switch;
        let on = device_id(device);
        let not_fitting = NoChord::OtherKey { key, on };
        let mut keys = self.gathered(first);
        keys.push(key);
        let all_in = |rule: &Rule| keys.iter().all(|k| rule.keys().any(|r| r == *k));
        let fitting = self.chords(device).filter(|(_, r)| all_in(r));
        let longest = fitting.map(|(_, r)| r.keys().count()).max();
        if device != first.device || longest.is_none() {
            // It does not belong to them and is handled after them.
            self.end_gathering(not_fitting);
            return self.resume(todo, Some(event));
        }
        self.wait(event, first);
        if longest == Some(keys.len()) {
            self.end_gathering(not_fitting);
            self.resume(todo, None);
        }
    }

    /// Decides what the gathered keys are; `why` is told if they are no chord.
    pub fn end_gathering(&mut self, why: NoChord) {
        let Some(place) = self.keys().undecided_at() else {
            return;
        };
        let Some(Down {
            switch, order, did, ..
        }) = self.keys().down.get(place).cloned()
        else {
            return;
        };
        let Did::Gathering { since, .. } = did else {
            return;
        };
        self.device = switch.device;
        self.pressed = since;
        let event = KeyEvent {
            at: since,
            order,
            switch,
            press: true,
        };
        self.keys().down.remove(place);
        let keys = self.gathered(switch);
        match self.longest(switch, &keys) {
            Some((id, rule)) => self.form(event, id, &rule),
            None => {
                if O::ON {
                    self.not_begun(event, why, keys);
                }
                self.note(Decision::Alone {
                    key: switch.key,
                    why,
                });
                self.press_alone(event);
            }
        }
    }

    /// The longest chord with `first` and others of `keys`; of two equally long
    /// ones the one that was complete first.
    fn longest(&self, first: Switch, keys: &[Key]) -> Option<(RuleId, Rule)> {
        let complete = |rule: &Rule| -> Option<usize> {
            let places = rule.keys().map(|k| keys.iter().position(|&g| g == k));
            places.collect::<Option<Vec<_>>>()?.into_iter().max()
        };
        let mut best: Option<((usize, usize), RuleId, &Rule)> = None;
        for (id, rule) in self.chords(first.device) {
            let Some(last) = complete(rule).filter(|_| rule.keys().any(|k| k == first.key)) else {
                continue;
            };
            let rank = (rule.keys().count(), keys.len() - last);
            if best.is_none_or(|(before, ..)| rank > before) {
                best = Some((rank, id, rule));
            }
        }
        best.map(|(_, id, rule)| (id, rule.clone()))
    }

    /// The chord `rule` begins, at the time of its first key.
    fn form(&mut self, event: KeyEvent, id: RuleId, rule: &Rule) {
        let first = event.switch;
        let mut downs = vec![(first, event.order)];
        for key in rule.keys().filter(|&k| k != first.key) {
            let member = Switch { key, ..first };
            // Not the release of an earlier press that waits, too.
            let press = |w: &KeyEvent| w.press && w.switch == member;
            let waiting = &mut self.keys().waiting;
            let at = waiting.iter().position(press);
            let Some(used) = at.and_then(|at| waiting.remove(at)) else {
                continue;
            };
            self.note(Decision::Joins {
                key,
                rule: id,
                first: first.key,
                nth: used.order,
            });
            downs.push((member, used.order));
        }
        // Their modifiers waited for another key than one of their own.
        for &(switch, _) in &downs {
            if let Some(latch) = self.take_latch(switch) {
                self.unlatch(latch, Ended::Cancelled);
            }
        }
        self.note(Decision::Chord { key: first.key });
        self.note(Decision::Matched { rule: id });
        let did = self.typing_by_itself(|step| step.act(event, id, &rule.action, false));
        let mut did = Some(did);
        for (switch, order) in downs {
            let did = did.take().unwrap_or(Did::Member { first });
            self.keys().down.push(Down {
                switch,
                order,
                rule: Some(id),
                did,
            });
        }
    }

    /// The time for the other keys is over.
    pub fn chord_time_is_up(&mut self, within: Micros) {
        self.end_gathering(NoChord::TimeUp { within });
    }

    /// Tells the chords that `first` waited for in vain together with `keys`. If
    /// the time is over, one of the others may still follow, too late.
    fn not_begun(&mut self, first: KeyEvent, why: NoChord, keys: Vec<Key>) {
        let all_in = |rule: &Rule| keys.iter().all(|k| rule.keys().any(|r| r == *k));
        let chords = self.chords(first.switch.device);
        let chords = chords.filter(|(_, r)| all_in(r)).map(|(id, _)| id);
        let chords: Vec<RuleId> = chords.collect();
        for &rule in chords.iter().take(MOST_TOLD) {
            let key = first.switch.key;
            self.note(Decision::CouldBegin { key, rule });
        }
        let NoChord::TimeUp { within } = why else {
            return;
        };
        self.keys().missed = Some(Missed {
            first,
            within,
            keys,
            chords,
        });
    }

    /// Whether `event` presses a key of a chord whose time is over, while the
    /// first key is still down. It is said once.
    pub fn too_late(&mut self, event: KeyEvent) -> Option<Decision> {
        let KeyEvent { at, switch, .. } = event;
        if !O::ON || !event.press || self.keys().is_down(event) {
            return None;
        }
        let missed = self.engine.keys.missed.as_ref()?;
        let first = missed.first;
        let keys = &self.engine.keys;
        let down = keys.down.iter().any(|d| d.order == first.order);
        // Its release may wait for another key.
        let up = |w: &KeyEvent| w.switch == first.switch && w.order > first.order;
        let still = down && !keys.waiting.iter().any(up);
        let same = first.switch.device == switch.device;
        if !same || !still || missed.keys.contains(&switch.key) {
            return None;
        }
        let block = self.engine.block(switch.device)?;
        let chords = missed
            .chords
            .iter()
            .filter_map(|&id| Some((id, block.rule(id)?)));
        let with = chords.filter(|(_, r)| r.keys().any(|k| k == switch.key));
        let (rule, _) = with.min_by_key(|(_, r)| r.keys().count())?;
        let within = missed.within;
        self.keys().missed = None;
        Some(Decision::TooLate {
            key: switch.key,
            first: first.switch.key,
            rule,
            after: at.saturating_sub(first.at),
            within,
        })
    }
}
