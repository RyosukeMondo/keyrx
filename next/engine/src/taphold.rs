//! Tap or hold?
//!
//! A tap-hold key is undecided from its press until
//! - it is released before its limit: a **tap**;
//! - a key pressed after it is released while it is still down: a **hold**
//!   (not for keys with [`Typing::Ignored`](crate::Typing));
//! - its limit passes: a **hold**.
//!
//! Keys pressed meanwhile wait and are handled in order after the decision,
//! so they use the right layer. A key that was already down does not wait.

use alloc::collections::VecDeque;

use crate::device::{Did, Down, KeyEvent};
use crate::engine::Step;
use crate::{Action, Decision, Micros, Observer, Outcome, RuleId, Why};

/// Most events that wait for one decision; then it is a hold.
const MOST_WAITING: usize = 32;

impl<O: Observer> Step<'_, O> {
    /// Handles one event, or lets it wait behind an undecided key.
    pub fn input(&mut self, event: KeyEvent) {
        let mut todo = VecDeque::from([event]);
        self.work(&mut todo);
    }

    fn work(&mut self, todo: &mut VecDeque<KeyEvent>) {
        while let Some(event) = todo.pop_front() {
            self.take(event, todo);
        }
    }

    fn take(&mut self, event: KeyEvent, todo: &mut VecDeque<KeyEvent>) {
        let KeyEvent { key, press, .. } = event;
        let Some(behind) = self.dev().undecided().map(|d| d.key) else {
            return self.run(event);
        };
        let waits = self.dev().waiting.iter().rev().find(|w| w.key == key);
        let its_press_waits = waits.is_some_and(|w| w.press);

        if press && its_press_waits {
            self.note(Decision::Repeat { key });
        } else if press {
            self.wait(event, behind);
            if self.dev().waiting.len() > MOST_WAITING {
                self.hold_undecided(Why::TooManyWaiting);
                self.resume(todo, None);
            }
        } else if key == behind {
            self.run(event);
            self.resume(todo, None);
        } else if !its_press_waits {
            self.run(event);
        } else if self.dev().typing_decides() {
            self.hold_undecided(Why::OtherKeyTyped(key));
            self.resume(todo, Some(event));
        } else {
            self.wait(event, behind);
        }
    }

    fn wait(&mut self, event: KeyEvent, behind: crate::Key) {
        let KeyEvent { key, press, .. } = event;
        self.note(Decision::Waits { key, press, behind });
        self.dev().waiting.push_back(event);
    }

    /// Puts what waited, then `then`, in front of `todo`.
    fn resume(&mut self, todo: &mut VecDeque<KeyEvent>, then: Option<KeyEvent>) {
        if let Some(event) = then {
            todo.push_front(event);
        }
        for event in core::mem::take(&mut self.dev().waiting).into_iter().rev() {
            let KeyEvent { key, press, .. } = event;
            self.note(Decision::Resumes { key, press });
            todo.push_front(event);
        }
    }

    /// An undecided key was released.
    pub fn released_undecided(&mut self, event: KeyEvent, rule: Option<RuleId>, since: Micros) {
        let Some(Action::TapHold {
            tap, hold, limit, ..
        }) = self.action_of(rule)
        else {
            return;
        };
        let after = event.at.saturating_sub(since);
        let decided = |outcome, why| Decision::Decided {
            key: event.key,
            rule: rule.unwrap_or(RuleId(u32::MAX)),
            outcome,
            why,
            after,
            limit,
        };
        if after >= limit {
            // Both events waited behind another key and were that far apart.
            self.note(decided(Outcome::Hold, Why::TimeUp));
            let did = self.start_hold(hold);
            self.undo(did);
        } else if let Some(tap) = tap {
            self.note(decided(Outcome::Tap, Why::ReleasedEarly));
            self.send(tap, true);
            self.send(tap, false);
        } else {
            self.note(decided(Outcome::Nothing, Why::ReleasedEarly));
        }
    }

    /// The undecided key becomes a hold.
    fn hold_undecided(&mut self, why: Why) {
        let Some((at, Down { key, rule, did })) = self.dev().undecided_at() else {
            return;
        };
        let (Did::Undecided { since, limit, .. }, Some(rule)) = (did, rule) else {
            return;
        };
        let Some(Action::TapHold { hold, .. }) = self.action_of(Some(rule)) else {
            return;
        };
        let after = self.now.saturating_sub(since);
        self.note(Decision::Decided {
            key,
            rule,
            outcome: Outcome::Hold,
            why,
            after,
            limit,
        });
        let did = self.start_hold(hold);
        if let Some(down) = self.dev().down.get_mut(at) {
            down.did = did;
        }
    }

    /// Decides what ran out of time by `now` on this keyboard.
    pub fn time_is_up(&mut self) {
        let now = self.now;
        let due = self.dev().undecided().is_some_and(|d| {
            matches!(d.did, Did::Undecided { since, limit, .. }
                if now.saturating_sub(since) >= limit)
        });
        if due {
            self.hold_undecided(Why::TimeUp);
        }
        while let Some(at) = self
            .dev()
            .latches
            .iter()
            .position(|l| l.timeout > 0 && now.saturating_sub(l.since) >= l.timeout)
        {
            let latch = self.dev().latches.remove(at);
            self.unlatch(latch);
        }
        if !self.dev().waiting.is_empty() && self.dev().undecided().is_none() {
            let mut todo = VecDeque::new();
            self.resume(&mut todo, None);
            self.work(&mut todo);
        }
    }
}
