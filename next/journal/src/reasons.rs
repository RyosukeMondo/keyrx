//! The parts of an explanation that need more than one decision: waiting for
//! another key, the end of the wait, and why no rule applied.

use keyrx_engine::{Action, Decision, DeviceId, Hold, Key, Micros, Term};

use crate::explain::{Kind, Open, Stage, Writer};

impl Writer<'_> {
    pub fn waiting(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        let words = self.words;
        match decision {
            Decision::Waits {
                key,
                press,
                behind,
                on,
                since,
            } => {
                let first = self.latest(on, behind, |o| o.stage == Stage::Handled);
                self.current = if press {
                    let card = self.oldest(device, key, |o| o.stage == Stage::Resumed);
                    card.or_else(|| Some(self.start(at, device, key)))
                } else {
                    let card = self.oldest(device, key, |o| o.let_go == Some(since));
                    card.or_else(|| self.latest(device, key, |o| o.let_go.is_none()))
                };
                if let Some(open) = self.now() {
                    if press {
                        open.stage = Stage::Waiting;
                        open.behind = first.or(open.behind);
                    } else {
                        open.let_go = Some(since);
                    }
                }
                let earlier = !press && self.now().is_some_and(|o| o.stage == Stage::Handled);
                if earlier || self.current.is_none() {
                    self.step(at, words.release_waits(behind));
                    self.current = first;
                    if let Some(open) = self.now() {
                        open.still.push(key);
                    }
                    self.step(at, words.still_counts(key));
                } else if first.is_some_and(|at| self.cards.get(at).is_some_and(Open::gathers)) {
                    self.step(at, words.waits_for_chord(press, behind));
                } else if on == device {
                    self.step(at, words.waits(press, behind));
                } else {
                    self.step(at, words.waits_for_other(press, behind));
                }
            }
            Decision::Resumes { key, press: true } => {
                self.current = self.latest(device, key, |o| o.stage == Stage::Waiting);
                if let Some(open) = self.now() {
                    open.stage = Stage::Resumed;
                    open.card.waited = at.saturating_sub(open.card.pressed);
                }
                self.step(at, words.resumes());
            }
            _ => {}
        }
    }

    pub fn chord(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        let words = self.words;
        match decision {
            Decision::Alone { key, why } => {
                self.current = self.undecided(device, key);
                self.step(at, words.alone(why));
            }
            Decision::Chord { key } => self.current = self.undecided(device, key),
            Decision::Joins { key, rule, first } => {
                self.current = self.latest(device, key, |o| o.stage == Stage::Waiting);
                let Some(rule) = self.rule(device, rule) else {
                    return;
                };
                if let Some(open) = self.now() {
                    open.stage = Stage::Handled;
                    open.rule = Some(rule);
                    open.card.waited = at.saturating_sub(open.card.pressed);
                }
                self.conclude(Kind::Rule, words.joins(rule, first), Some(rule.line));
                self.step(at, words.matched(rule));
            }
            _ => {}
        }
    }

    /// The card of `key`, which is handled but not decided. It may be closed
    /// already: a release is handled first. Later presses of the same key are
    /// still waiting.
    fn undecided(&self, device: DeviceId, key: Key) -> Option<usize> {
        self.cards.iter().position(|o| {
            o.key == key
                && o.card.keyboard == device.0
                && o.stage == Stage::Handled
                && o.card.kind == Kind::Undecided
        })
    }

    /// Why no rule applied. If the key for the missing layer was down but not
    /// decided when this one was pressed, and then became a tap, that is why.
    pub fn unchanged(&self) -> String {
        let words = self.words;
        let Some(open) = self.current.and_then(|at| self.cards.get(at)) else {
            return words.unchanged(None);
        };
        let behind = open.behind.and_then(|at| self.cards.get(at));
        let behind = behind.filter(|b| matches!(b.card.kind, Kind::Tap | Kind::Nothing));
        let behind = behind.and_then(|b| match b.rule?.action {
            Action::TapHold { hold, .. } => Some((b.key, hold)),
            _ => None,
        });
        for &(rule, term) in open.skipped.iter().rev() {
            if let (Some((key, Hold::Layer(would))), Some(Term::Layer(needs, true))) =
                (behind, rule.when.get(term))
            {
                if would == *needs {
                    let text = words.unchanged(Some(&words.skipped(rule, term)));
                    return text + &words.too_early(key);
                }
            }
        }
        let last = open.skipped.last();
        words.unchanged(last.map(|&(r, term)| words.skipped(r, term)).as_deref())
    }

    pub fn decided(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        let Decision::Decided {
            key,
            outcome,
            why,
            after,
            limit,
            ..
        } = decision
        else {
            return;
        };
        self.current = self.undecided(device, key);
        let mut text = self.words.decided(outcome, why, after, limit);
        self.step(at, text.clone());
        let still = self.now().map(|open| core::mem::take(&mut open.still));
        for key in still.unwrap_or_default() {
            text = format!("{text} {}", self.words.still_counts(key));
        }
        let kind = match outcome {
            keyrx_engine::Outcome::Tap => Kind::Tap,
            keyrx_engine::Outcome::Hold => Kind::Hold,
            keyrx_engine::Outcome::Nothing => Kind::Nothing,
        };
        self.conclude(kind, text, None);
        if let Some(open) = self.now() {
            open.card.limit = Some(limit);
        }
    }
}
