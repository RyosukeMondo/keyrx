//! The parts of an explanation that need more than one decision: waiting for
//! another key, the end of the wait, chords, and why no rule applied.

use keyrx_engine::{
    Decision, DeviceId, Key, Micros, NoChord, Outcome, Rule, RuleId, Skipped, NEVER,
};

use crate::explain::{Kind, Writer};
use crate::follow::Whose;

/// A key that comes this long after the time for a chord was hardly meant for
/// it: then only a step says so, not the answer.
const NEARLY: Micros = 300_000;

impl Writer<'_> {
    pub fn waiting(&mut self, at: Micros, device: DeviceId, decision: Decision, whose: Whose) {
        let words = self.words;
        match decision {
            Decision::Waits {
                key,
                press,
                behind,
                on,
                ..
            } => {
                let known = whose.press.and_then(|at| self.follow.presses.get(at));
                let done = !press && known.is_none_or(|p| p.handled);
                self.step(
                    at,
                    if done {
                        words.release_waits(behind)
                    } else if press && self.follow.gathers(whose.other) {
                        words.waits_for_chord(behind)
                    } else if press && device != on {
                        words.waits_for_other(behind)
                    } else {
                        words.waits(press, behind)
                    },
                );
                if let Some(still) = whose.still {
                    let text = words.still_counts(key, still);
                    self.current = whose.other;
                    self.step(at, text.clone());
                    if let Some(open) = self.now() {
                        open.still.push(text);
                    }
                }
            }
            Decision::Resumes { press: true, .. } => {
                self.waited(at);
                self.step(at, words.resumes());
            }
            _ => {}
        }
    }

    fn waited(&mut self, at: Micros) {
        if let Some(open) = self.now() {
            open.card.waited = at.saturating_sub(open.card.pressed);
        }
    }

    pub fn chord(&mut self, at: Micros, device: DeviceId, decision: Decision, whose: Whose) {
        let words = self.words;
        match decision {
            Decision::Alone { why, .. } => {
                let Some(place) = whose.press else {
                    return;
                };
                let Some(press) = self.follow.presses.get(place) else {
                    return;
                };
                let taken = |id| matches!(why, NoChord::TimeUp { within } if self.follow.was_taken(place, id, within));
                let (taken, chords): (Vec<_>, Vec<_>) =
                    press.could_begin.iter().partition(|&&id| taken(id));
                let rules = |ids: Vec<RuleId>| -> Vec<&Rule> {
                    let rules = ids.into_iter().filter_map(|id| self.rule(device, id));
                    rules.collect()
                };
                let (taken, chords) = (rules(taken), rules(chords));
                let more = (!taken.is_empty()).then(|| words.taken(&taken));
                let text = (more.is_none() || !chords.is_empty())
                    .then(|| words.alone(why, &press.waited_with, &chords, device));
                for text in text.into_iter().chain(more) {
                    self.step(at, text);
                }
            }
            Decision::Joins { rule, first, .. } => {
                let Some(rule) = self.rule(device, rule) else {
                    return;
                };
                self.waited(at);
                self.conclude(Kind::Rule, words.joins(rule, first), Some(rule.line));
                self.step(at, words.matched(rule));
            }
            Decision::TooLate {
                key,
                first,
                rule,
                after,
                within,
            } => {
                let Some(rule) = self.rule(device, rule) else {
                    return;
                };
                let text = words.too_late((key, first), rule, after, within);
                for card in [whose.other, whose.press] {
                    self.current = card;
                    self.step(at, text.clone());
                    if let Some(open) = self.now().filter(|_| after <= within + NEARLY) {
                        open.remark = Some(text.clone());
                    }
                }
            }
            _ => {}
        }
    }

    /// Why no rule applied. If the key for the missing layer was down but not
    /// decided when this one was pressed, and then became a tap, that is why.
    pub fn unchanged(&self, device: DeviceId, key: Key) -> String {
        let words = self.words;
        let skipped = |skipped: Skipped| {
            let rule = self.rule(device, skipped.rule)?;
            Some(words.unchanged(&words.skipped(rule, skipped)))
        };
        if let Some(tap) = self.current.and_then(|at| self.follow.was_tap(at)) {
            let layer = Skipped {
                rule: tap.rule,
                term: tap.term,
                unknown: false,
            };
            let text = skipped(layer).unwrap_or_default();
            return text + &words.was_tap(tap.key, tap.why);
        }
        let press = self.current.and_then(|at| self.follow.presses.get(at));
        let last = press.and_then(|p| p.skipped.last());
        last.and_then(|&last| skipped(last)).unwrap_or_else(|| {
            let block = self.follow.block(device);
            let block = block.and_then(|at| words.keymap.blocks.get(at));
            let in_chord = |r: &Rule| r.is_chord() && r.keys().any(|k| k == key);
            words.no_rule(block.is_some_and(|b| b.rules().iter().any(in_chord)))
        })
    }

    /// A key that was held is tapped after all, because it is released first.
    pub fn rolled(&mut self, at: Micros, over: Key) {
        let text = self.words.rolled(over);
        self.step(at, text.clone());
        self.conclude(Kind::Tap, text, None);
    }

    pub fn decided(&mut self, at: Micros, decision: Decision) {
        let Decision::Decided {
            outcome,
            why,
            after,
            limit,
            ..
        } = decision
        else {
            return;
        };
        let mut text = self.words.decided(outcome, why, after, limit);
        self.step(at, text.clone());
        let still = self.now().map(|open| core::mem::take(&mut open.still));
        for more in still.unwrap_or_default() {
            text = format!("{text} {more}");
        }
        let kind = match outcome {
            Outcome::Tap => Kind::Tap,
            Outcome::Hold => Kind::Hold,
            Outcome::Nothing => Kind::Nothing,
        };
        self.conclude(kind, text, None);
        if let Some(open) = self.now() {
            open.card.limit = (limit != NEVER).then_some(limit);
        }
    }
}
