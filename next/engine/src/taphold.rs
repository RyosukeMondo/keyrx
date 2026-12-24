//! Tap or hold?
//!
//! A tap-hold key is undecided from its press until
//! - it is released before its limit: a **tap**;
//! - a key pressed after it is released while it is still down: a **hold**
//!   (not for keys with [`Typing::Ignored`](crate::Typing));
//! - its limit passes: a **hold**.
//!
//! Keys pressed meanwhile wait and are handled in order after the decision,
//! so the layer this key switches on applies to them. A second tap-hold key
//! among them is judged by when it was pressed. Keys of every keyboard wait,
//! since modifiers and layers are for the whole computer.
//!
//! The release of a key that was down before waits as well if it would change
//! modifiers or layers: they were on when the undecided key was pressed, so
//! they still count for it. Any other key is released at once. In the same way
//! a one-shot modifier that runs out meanwhile stays for the keys that were
//! pressed in time.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::keys::{Did, Down, KeyEvent, Latch, Switch};
use crate::step::{device_id, Step};
use crate::{Action, Decision, Ended, Micros, Observer, Outcome, RuleId, Why};

/// Most events that wait for one decision; then it is a hold.
const MOST_WAITING: usize = 32;

impl<O: Observer> Step<'_, O> {
    /// Handles one event, or lets it wait behind an undecided key.
    pub fn input(&mut self, event: KeyEvent) {
        self.work(VecDeque::from([event]));
    }

    /// Does what is due by now without a key event.
    pub fn time_passed(&mut self) {
        self.work(VecDeque::new());
    }

    /// Handles `todo` in order, and whatever falls due before each event at
    /// the time it was typed.
    fn work(&mut self, mut todo: VecDeque<KeyEvent>) {
        loop {
            let until = todo.front().map_or(self.now, |event| event.at);
            let due = self.keys().deadlines().map(|(at, _)| at).min();
            if let Some(due) = due.filter(|&due| due <= until) {
                self.time_is_up(due, &mut todo);
            } else if let Some(event) = todo.pop_front() {
                self.take(event, &mut todo);
            } else {
                return;
            }
        }
    }

    fn take(&mut self, event: KeyEvent, todo: &mut VecDeque<KeyEvent>) {
        let KeyEvent { at, switch, press } = event;
        let Some(behind) = self.keys().undecided().map(|d| d.switch) else {
            return self.run(event);
        };
        let keys = self.keys();
        let waits = keys.waiting.iter().rev().find(|w| w.switch == switch);
        let waits = waits.map(|w| w.press);

        if press && waits.unwrap_or_else(|| keys.place(switch).is_some()) {
            self.device = switch.device;
            self.note(Decision::Repeat { key: switch.key });
        } else if press {
            self.wait_or_decide(event, behind, todo);
        } else if switch == behind {
            self.run(event);
            self.resume(todo, None);
        } else if waits != Some(true) && keys.colours_others(switch) {
            self.wait_or_decide(event, behind, todo);
        } else if waits != Some(true) {
            self.run(event);
        } else if keys.typing_decides() {
            self.hold_undecided(Why::OtherKeyTyped(switch.key), at);
            self.resume(todo, Some(event));
        } else {
            self.wait(event, behind);
        }
    }

    fn wait_or_decide(&mut self, event: KeyEvent, behind: Switch, todo: &mut VecDeque<KeyEvent>) {
        self.wait(event, behind);
        if self.keys().waiting.len() > MOST_WAITING {
            self.hold_undecided(Why::TooManyWaiting, event.at);
            self.resume(todo, None);
        }
    }

    fn wait(&mut self, event: KeyEvent, behind: Switch) {
        self.device = event.switch.device;
        self.note(Decision::Waits {
            key: event.switch.key,
            press: event.press,
            behind: behind.key,
            on: device_id(behind.device),
            since: event.at,
        });
        self.keys().waiting.push_back(event);
    }

    /// Puts what waited, then `then`, in front of `todo`.
    fn resume(&mut self, todo: &mut VecDeque<KeyEvent>, then: Option<KeyEvent>) {
        if let Some(event) = then {
            todo.push_front(event);
        }
        for event in core::mem::take(&mut self.keys().waiting).into_iter().rev() {
            let KeyEvent { switch, press, .. } = event;
            self.device = switch.device;
            self.note(Decision::Resumes {
                key: switch.key,
                press,
            });
            todo.push_front(event);
        }
    }

    /// The undecided key went away: what waited for it goes on.
    pub fn nothing_to_wait_for(&mut self) {
        let mut todo = VecDeque::new();
        self.resume(&mut todo, None);
        self.work(todo);
    }

    /// An undecided key was released.
    pub fn released_undecided(&mut self, event: KeyEvent, rule: Option<RuleId>, since: Micros) {
        let Some(Action::TapHold { tap, limit, .. }) = self.action_of(rule) else {
            return;
        };
        let after = event.at.saturating_sub(since);
        let decided = |outcome| Decision::Decided {
            key: event.switch.key,
            rule: rule.unwrap_or(RuleId(u32::MAX)),
            outcome,
            why: Why::ReleasedEarly,
            after,
            limit,
        };
        if let Some(tap) = tap {
            self.note(decided(Outcome::Tap));
            self.send(tap, true);
            self.send(tap, false);
        } else {
            self.note(decided(Outcome::Nothing));
        }
    }

    /// The undecided key becomes a hold at `at`.
    fn hold_undecided(&mut self, why: Why, at: Micros) {
        let Some(place) = self.keys().undecided_at() else {
            return;
        };
        let Some(Down { switch, rule, did }) = self.keys().down.get(place).cloned() else {
            return;
        };
        self.device = switch.device;
        let (Did::Undecided { since, limit, .. }, Some(rule)) = (did, rule) else {
            return;
        };
        let Some(Action::TapHold { hold, .. }) = self.action_of(Some(rule)) else {
            return;
        };
        let after = at.saturating_sub(since);
        self.note(Decision::Decided {
            key: switch.key,
            rule,
            outcome: Outcome::Hold,
            why,
            after,
            limit,
        });
        let did = self.start_hold(hold);
        if let Some(down) = self.keys().down.get_mut(place) {
            down.did = did;
        }
    }

    /// Decides what runs out at `due`.
    fn time_is_up(&mut self, due: Micros, todo: &mut VecDeque<KeyEvent>) {
        let over = |l: &Latch| l.due().is_some_and(|d| d <= due);
        if let Some(Down { switch, did, .. }) = self.keys().undecided().cloned() {
            self.outlast(switch, over);
            if did.due().is_some_and(|d| d <= due) {
                // What waited was typed before anything else that is due.
                self.hold_undecided(Why::TimeUp, due);
                self.resume(todo, None);
            }
            return;
        }
        while let Some(at) = self.keys().latches.iter().position(over) {
            let latch = self.keys().latches.remove(at);
            self.unlatch(latch, Ended::TimeUp);
        }
    }

    /// One-shot modifiers that are `over` stay for `behind`.
    fn outlast(&mut self, behind: Switch, over: impl Fn(&Latch) -> bool) {
        let mut kept = Vec::new();
        for latch in &mut self.keys().latches {
            if over(latch) && !latch.outlasts {
                latch.outlasts = true;
                kept.push((latch.switch.device, latch.modifier));
            }
        }
        for (device, modifier) in kept {
            self.device = device;
            self.note(Decision::Outlasts {
                modifier,
                behind: behind.key,
                on: device_id(behind.device),
            });
        }
    }
}
