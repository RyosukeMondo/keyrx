//! Tap or hold?
//!
//! A tap-hold key is undecided from its press until
//! - it is released before its limit: a **tap**;
//! - a key pressed after it is released while it is still down: a **hold**
//!   (not for keys with [`Typing::Ignored`](crate::Typing));
//! - with [`Typing::AtOnce`](crate::Typing), a key is pressed after it: a **hold**;
//!   For a layer, so does the release of another such key that was held already,
//!   which is then tapped: rolling over two of them types the first;
//! - with [`Typing::OtherHand`](crate::Typing), a key of the same hand is typed
//!   before any key of the other hand is pressed: a **tap**;
//! - its limit passes: a **hold**.
//!
//! With a `pause` it is a tap from the start if something was typed just before.
//!
//! Keys pressed meanwhile wait and are handled in order after the decision,
//! so the layer this key switches on applies to them. A second tap-hold key
//! among them is judged by when it was pressed. Keys of every keyboard wait,
//! since modifiers and layers are for the whole computer.
//!
//! The release of a modifier or layer key that was down before waits as well:
//! it was down when the undecided key was pressed, so it still counts for it.
//! Any other key, a combination that types included, is released at once. In the same way
//! a one-shot modifier that runs out meanwhile stays for the keys that were
//! pressed in time.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::keys::{Did, Down, KeyEvent, Latch, Switch};
use crate::step::{device_id, Step};
use crate::Hold;
use crate::{
    Action, Decision, Ended, Key, Micros, NoChord, Observer, Outcome, RuleId, Typing, Why,
};

/// Most events that wait for one decision; then it is a hold.
const MOST_WAITING: usize = 32;

impl<O: Observer> Step<'_, O> {
    /// Handles one event, or lets it wait behind an undecided key.
    pub fn input(&mut self, event: KeyEvent) {
        let late = self.too_late(event);
        self.work(VecDeque::from([event]));
        if let Some(late) = late {
            self.device = event.switch.device;
            self.note(late);
        }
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
                return self.give_back_at_rest();
            }
        }
    }

    fn take(&mut self, event: KeyEvent, todo: &mut VecDeque<KeyEvent>) {
        let KeyEvent {
            at, switch, press, ..
        } = event;
        let Some(behind) = self.keys().undecided().map(|d| d.switch) else {
            return self.run(event);
        };
        let rolls = !press && self.rolls(event);
        let keys = self.keys();
        let waits = keys.waiting.iter().rev().find(|w| w.switch == switch);
        let waits = waits.map(|w| w.press);

        if press && keys.is_down(event) {
            self.device = switch.device;
            self.note(Decision::Repeat { key: switch.key });
        } else if press && keys.gathering() {
            self.gather(event, behind, todo);
        } else if press && keys.typing() == Some(Typing::AtOnce) {
            self.hold_undecided(Why::OtherKeyPressed(switch.key), at);
            self.resume(todo, Some(event));
        } else if press {
            if self.ends_as_tap(switch, behind) {
                self.wait(event, behind);
                self.tap_undecided(Why::SameHand(switch.key), at);
                self.resume(todo, None);
            } else {
                self.wait_or_decide(event, behind, todo);
            }
        } else if keys.gathering() && (switch == behind || waits == Some(true)) {
            self.end_gathering(NoChord::Released(switch.key));
            self.resume(todo, Some(event));
        } else if switch == behind {
            self.run(event);
            self.resume(todo, None);
        } else if waits != Some(true) && rolls {
            self.roll(event, behind);
            self.resume(todo, Some(event));
        } else if waits != Some(true) && keys.colours_others(event) {
            self.wait_or_decide(event, behind, todo);
        } else if waits != Some(true) {
            self.run(event);
        } else {
            match keys.typing() {
                Some(Typing::Decides) => self.hold_undecided(Why::OtherKeyTyped(switch.key), at),
                Some(Typing::OtherHand) if self.same_hand(switch, behind) => {
                    if self.other_hand_waits(behind, switch) {
                        return self.wait(event, behind);
                    }
                    self.tap_undecided(Why::SameHand(switch.key), at);
                }
                Some(Typing::OtherHand) => {
                    self.hold_undecided(Why::OtherKeyTyped(switch.key), at);
                }
                Some(Typing::Ignored | Typing::AtOnce) | None => return self.wait(event, behind),
            }
            self.resume(todo, Some(event));
        }
    }

    /// Whether `event` releases a held key while the undecided one was pressed
    /// after it; both switch a layer, and decide at once.
    fn rolls(&self, event: KeyEvent) -> bool {
        let keys = &self.engine.keys;
        let down = keys.place(event).and_then(|at| keys.down.get(at));
        let ours = |device, rule| {
            let block = self.engine.block(device);
            let action = block.and_then(|b| b.rule(rule)).map(|r| &r.action);
            let at_once = Typing::AtOnce;
            matches!(action, Some(Action::TapHold { typing, hold: Hold::Layer(_), .. }) if *typing == at_once)
        };
        let held = |down: &Down| down.rule.is_some_and(|r| ours(down.switch.device, r));
        let behind = keys.undecided();
        behind.is_some_and(|d| d.rule.is_some_and(|r| ours(d.switch.device, r)))
            && down.is_some_and(|d| held(d) && keys.colours_others(event))
    }

    /// The held key of `event` is tapped, as it is under its own layer and with
    /// what was down when the undecided key `over` was pressed; `over` becomes
    /// a hold.
    fn roll(&mut self, event: KeyEvent, over: Switch) {
        let KeyEvent { at, switch, .. } = event;
        self.device = switch.device;
        if let Some(Did::Undecided { since, .. }) = self.keys().undecided().map(|d| &d.did) {
            self.pressed = *since;
        }
        self.note(Decision::Rolled {
            key: switch.key,
            over: over.key,
            on: device_id(over.device),
            nth: event.order,
        });
        let rule = self.engine.rule_for(device_id(switch.device), switch.key);
        let keys = match self.action_of(rule) {
            Some(Action::TapHold { tap: keys, .. } | Action::Keys(keys)) => keys,
            _ => Vec::new(),
        };
        self.typing_by_itself(|step| {
            step.type_keys(&keys);
            Did::Nothing
        });
        self.hold_undecided(Why::OtherKeyRolled(switch.key), at);
    }

    /// Whether a key of the other hand than `undecided` was pressed before
    /// `switch` and waits. That one decides: somebody rolling a word lets go of
    /// the undecided key first, which is a tap anyway.
    fn other_hand_waits(&self, undecided: Switch, switch: Switch) -> bool {
        let presses = self.engine.keys.waiting.iter().filter(|w| w.press);
        let mut before = presses.take_while(|w| w.switch != switch);
        before.any(|w| !self.same_hand(w.switch, undecided))
    }

    /// Whether pressing `switch` makes the undecided key a tap: it is of the
    /// same hand and only types, so nobody holds the two together.
    fn ends_as_tap(&mut self, switch: Switch, undecided: Switch) -> bool {
        self.keys().typing() == Some(Typing::OtherHand)
            && self.same_hand(switch, undecided)
            && self.only_types(switch)
            && !self.other_hand_waits(undecided, switch)
    }

    fn wait_or_decide(&mut self, event: KeyEvent, behind: Switch, todo: &mut VecDeque<KeyEvent>) {
        self.wait(event, behind);
        if self.keys().waiting.len() > MOST_WAITING {
            if self.keys().gathering() {
                self.end_gathering(NoChord::TooManyWaiting);
            } else {
                self.hold_undecided(Why::TooManyWaiting, event.at);
            }
            self.resume(todo, None);
        }
    }

    pub fn wait(&mut self, event: KeyEvent, behind: Switch) {
        self.device = event.switch.device;
        self.note(Decision::Waits {
            key: event.switch.key,
            press: event.press,
            behind: behind.key,
            on: device_id(behind.device),
            since: event.at,
            nth: event.order,
        });
        self.keys().waiting.push_back(event);
    }

    /// Puts what waited, then `then`, in front of `todo`.
    pub fn resume(&mut self, todo: &mut VecDeque<KeyEvent>, then: Option<KeyEvent>) {
        if let Some(event) = then {
            todo.push_front(event);
        }
        for event in core::mem::take(&mut self.keys().waiting).into_iter().rev() {
            let KeyEvent {
                switch,
                press,
                order,
                ..
            } = event;
            self.device = switch.device;
            self.note(Decision::Resumes {
                key: switch.key,
                press,
                nth: order,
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
        self.pressed = since;
        let after = event.at.saturating_sub(since);
        let decided = |outcome| Decision::Decided {
            key: event.switch.key,
            rule: rule.unwrap_or(RuleId(u32::MAX)),
            outcome,
            why: Why::ReleasedEarly,
            after,
            limit,
        };
        self.note(decided(outcome_of(&tap)));
        self.type_keys(&tap);
    }

    /// The undecided key is a tap at `at` although it is still down. From then
    /// on it is an ordinary key: the tap key is down for as long as it is.
    fn tap_undecided(&mut self, why: Why, at: Micros) {
        let Some(place) = self.keys().undecided_at() else {
            return;
        };
        let Some(Down {
            switch, rule, did, ..
        }) = self.keys().down.get(place).cloned()
        else {
            return;
        };
        self.device = switch.device;
        let (Did::Undecided { since, .. }, Some(rule)) = (did, rule) else {
            return;
        };
        self.pressed = since;
        let did = self.typing_by_itself(|step| {
            step.tap_at_once(switch.key, rule, why, at.saturating_sub(since))
        });
        if let Some(down) = self.keys().down.get_mut(place) {
            down.did = did;
        }
    }

    /// Starts the tap side of a tap-hold key that stays down.
    pub fn tap_at_once(&mut self, key: Key, rule: RuleId, why: Why, after: Micros) -> Did {
        let Some(Action::TapHold { tap, limit, .. }) = self.action_of(Some(rule)) else {
            return Did::Nothing;
        };
        self.note(Decision::Decided {
            key,
            rule,
            outcome: outcome_of(&tap),
            why,
            after,
            limit,
        });
        self.hold_tap(&tap)
    }

    /// The undecided key becomes a hold at `at`.
    fn hold_undecided(&mut self, why: Why, at: Micros) {
        let Some(place) = self.keys().undecided_at() else {
            return;
        };
        let Some(Down {
            switch, rule, did, ..
        }) = self.keys().down.get(place).cloned()
        else {
            return;
        };
        self.device = switch.device;
        let (Did::Undecided { since, limit, .. }, Some(rule)) = (did, rule) else {
            return;
        };
        let Some(Action::TapHold { hold, .. }) = self.action_of(Some(rule)) else {
            return;
        };
        self.pressed = since;
        let after = at.saturating_sub(since);
        self.note(Decision::Decided {
            key: switch.key,
            rule,
            outcome: Outcome::Hold,
            why,
            after,
            limit,
        });
        let did = self.typing_by_itself(|step| step.start_hold(hold));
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
                if let Did::Gathering { within, .. } = did {
                    self.chord_time_is_up(within);
                } else {
                    self.hold_undecided(Why::TimeUp, due);
                }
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
                kept.push((latch.switch, latch.modifier));
            }
        }
        for (switch, modifier) in kept {
            self.device = switch.device;
            self.note(Decision::Outlasts {
                key: switch.key,
                modifier,
                behind: behind.key,
                on: device_id(behind.device),
            });
        }
    }
}

fn outcome_of(tap: &[Key]) -> Outcome {
    if tap.is_empty() {
        Outcome::Nothing
    } else {
        Outcome::Tap
    }
}
