//! What the engine decided about each key, for programs that show it in their
//! own way. The fields are listed in `docs/rebuild/21-linux-host.md`.
//!
//! There is one list for each card of `keyrx_journal::explain`, in the same
//! order, so a new key begins here exactly when it begins there.

use keyrx_engine::{
    Action, Decision, DeviceId, Ended, Engine, Key, Keymap, Micros, NoChord, Ordinary, Outcome,
    RuleId, Why,
};
use keyrx_journal::{Handled, Recording};
use serde_json::{json, Map, Value};

use crate::protocol::RuleRef;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Waiting,
    Resumed,
    Handled,
}

struct Press {
    key: Key,
    keyboard: DeviceId,
    released: bool,
    /// When it was released, if it was still waiting then.
    let_go: Option<Micros>,
    stage: Stage,
    decided: bool,
    latched: Option<Key>,
    facts: Vec<Value>,
}

struct Sorter<'a> {
    keymap: &'a Keymap,
    engine: Engine,
    presses: Vec<Press>,
    current: Option<usize>,
    /// The press whose one-shot modifier is being released meanwhile.
    ending: Option<usize>,
}

/// The decisions about each key of a replayed recording.
#[must_use]
pub fn facts(
    recording: &Recording,
    handled: &[Handled],
    keymap: &std::sync::Arc<Keymap>,
) -> Vec<Vec<Value>> {
    let mut sorter = Sorter {
        keymap,
        engine: recording.engine(keymap),
        presses: Vec::new(),
        current: None,
        ending: None,
    };
    for call in handled {
        (sorter.current, sorter.ending) = (None, None);
        for &(at, keyboard, decision) in &call.decisions {
            sorter.find(keyboard, decision);
            sorter.note(at, keyboard, decision);
            sorter.after(decision);
        }
    }
    sorter.presses.into_iter().map(|p| p.facts).collect()
}

impl Sorter<'_> {
    fn latest(&self, on: DeviceId, key: Key, is: impl Fn(&Press) -> bool) -> Option<usize> {
        let fits = |p: &Press| p.key == key && p.keyboard == on && !p.released && is(p);
        self.presses.iter().rposition(fits)
    }

    fn oldest(&self, on: DeviceId, key: Key, is: impl Fn(&Press) -> bool) -> Option<usize> {
        let fits = |p: &Press| p.key == key && p.keyboard == on && !p.released && is(p);
        self.presses.iter().position(fits)
    }

    /// Handled but not decided. It may be released already.
    fn undecided(&self, on: DeviceId, key: Key) -> Option<usize> {
        let waits = |p: &Press| p.stage == Stage::Handled && !p.decided;
        let fits = |p: &Press| p.key == key && p.keyboard == on && waits(p);
        self.presses.iter().position(fits)
    }

    fn start(&mut self, keyboard: DeviceId, key: Key) -> usize {
        self.presses.push(Press {
            key,
            keyboard,
            released: false,
            let_go: None,
            stage: Stage::Waiting,
            decided: false,
            latched: None,
            facts: Vec::new(),
        });
        self.presses.len() - 1
    }

    fn now(&mut self) -> Option<&mut Press> {
        self.presses.get_mut(self.current?)
    }

    fn rule(&self, on: DeviceId, id: RuleId) -> Option<RuleRef> {
        let block = self.engine.block_of(on)?;
        let rule = id.0;
        Some(RuleRef { block, rule })
    }

    /// Whether `id` waits for something before it is decided.
    fn is_tap_hold(&self, on: DeviceId, id: RuleId) -> bool {
        let block = self.engine.block_of(on);
        let block = block.and_then(|b| self.keymap.blocks.get(b));
        let rule = block.and_then(|b| b.rule(id));
        rule.is_some_and(|r| matches!(r.action, Action::TapHold { .. }))
    }

    /// Whose press a decision is about, and how far that is now.
    fn find(&mut self, on: DeviceId, decision: Decision) {
        match decision {
            Decision::Input { key, press: true } => {
                let press = self.oldest(on, key, |p| p.stage != Stage::Handled);
                self.current = press.or_else(|| Some(self.start(on, key)));
                self.is_at(Stage::Handled);
            }
            Decision::Input { key, press: false } => self.current = self.oldest(on, key, |_| true),
            Decision::Repeat { key } => self.current = self.latest(on, key, |_| true),
            Decision::Waits { .. } => self.waits(on, decision),
            Decision::Resumes { key, press: true } => {
                self.current = self.latest(on, key, |p| p.stage == Stage::Waiting);
                self.is_at(Stage::Resumed);
            }
            Decision::Alone { key, .. } | Decision::Chord { key } => {
                self.current = self.undecided(on, key);
            }
            Decision::Decided { key, .. } => {
                self.current = self.undecided(on, key);
                self.is_decided();
            }
            Decision::Joins { key, .. } => {
                self.current = self.latest(on, key, |p| p.stage == Stage::Waiting);
                self.is_at(Stage::Handled);
                self.is_decided();
            }
            Decision::Matched { rule } if !self.is_tap_hold(on, rule) => self.is_decided(),
            Decision::PassedThrough { .. } | Decision::NotLatched { .. } => self.is_decided(),
            Decision::Latched { modifier } => {
                if let Some(press) = self.now() {
                    press.latched = Some(modifier);
                }
            }
            Decision::Outlasts { modifier, .. } => self.current = self.latched(on, modifier),
            Decision::Unlatched { modifier, .. } => self.ending = self.latched(on, modifier),
            _ => {}
        }
        if let Decision::Waits {
            press: false,
            since,
            ..
        } = decision
        {
            if let Some(press) = self.now() {
                press.let_go = Some(since);
            }
        }
    }

    fn waits(&mut self, on: DeviceId, decision: Decision) {
        let Decision::Waits {
            key, press, since, ..
        } = decision
        else {
            return;
        };
        if press {
            let resumed = self.oldest(on, key, |p| p.stage == Stage::Resumed);
            self.current = resumed.or_else(|| Some(self.start(on, key)));
            self.is_at(Stage::Waiting);
        } else {
            let same = self.oldest(on, key, |p| p.let_go == Some(since));
            self.current = same.or_else(|| self.latest(on, key, |p| p.let_go.is_none()));
        }
    }

    fn is_at(&mut self, stage: Stage) {
        if let Some(press) = self.now() {
            press.stage = stage;
        }
    }

    fn is_decided(&mut self) {
        if let Some(press) = self.now() {
            press.decided = true;
        }
    }

    fn latched(&self, on: DeviceId, modifier: Key) -> Option<usize> {
        let made = |p: &Press| p.latched == Some(modifier) && p.keyboard == on;
        self.presses.iter().rposition(made)
    }

    fn note(&mut self, at: Micros, on: DeviceId, decision: Decision) {
        let mut fact = Map::new();
        fact.insert("at".into(), json!(at));
        if let Value::Object(more) = self.words(on, decision) {
            fact.extend(more);
        }
        let aside = matches!(
            decision,
            Decision::Unlatched { .. } | Decision::Sent { .. } | Decision::Shared { .. }
        );
        let whose = self.ending.filter(|_| aside).or(self.current);
        if let Some(press) = whose.and_then(|at| self.presses.get_mut(at)) {
            press.facts.push(Value::Object(fact));
        }
    }

    /// What the decision ends.
    fn after(&mut self, decision: Decision) {
        match decision {
            Decision::Input { press: false, .. } => {
                if let Some(press) = self.now() {
                    press.released = true;
                }
            }
            Decision::Unlatched { ended, .. } => {
                if let Some(press) = self.ending.and_then(|at| self.presses.get_mut(at)) {
                    press.latched = None;
                }
                if ended == Ended::PressedAgain {
                    self.ending = None;
                }
            }
            Decision::Sent { .. } | Decision::Shared { .. } => self.ending = None,
            Decision::Outlasts { behind, on, .. } => {
                // What follows is about the key that comes in time for it.
                self.current = self.latest(on, behind, |p| p.stage == Stage::Handled);
            }
            _ => {}
        }
    }

    fn words(&self, on: DeviceId, decision: Decision) -> Value {
        let rule = |id: RuleId| json!(self.rule(on, id));
        let layer = |id: keyrx_engine::LayerId| json!(self.keymap.layers.get(usize::from(id.0)));
        match decision {
            Decision::Input { key, press } => event("input", key, press),
            Decision::Repeat { key } => event("repeat", key, true),
            Decision::Resumes { key, press } => event("resumes", key, press),
            Decision::Sent { key, press } => event("sent", key, press),
            Decision::Shared { key, press } => event("shared", key, press),
            Decision::Waits {
                key,
                press,
                behind,
                on,
                ..
            } => json!({"what": "waits", "key": name(key), "press": press,
                "behind": name(behind), "keyboard": on.0}),
            Decision::Skipped { rule: id, term } => {
                json!({"what": "skipped", "rule": rule(id), "term": term})
            }
            Decision::Matched { rule: id } => json!({"what": "matched", "rule": rule(id)}),
            Decision::PassedThrough { key } => about("passed_through", key),
            Decision::Chord { key } => about("chord", key),
            Decision::Again { key } => about("again", key),
            Decision::ReleasedAsPressed { key, rule: id } => {
                json!({"what": "released_as_pressed", "key": name(key), "rule": id.map(rule)})
            }
            Decision::Gathers { key, within } => {
                json!({"what": "gathers", "key": name(key), "within": within})
            }
            Decision::Alone { key, why } => alone(key, why),
            Decision::Joins {
                key,
                rule: id,
                first,
            } => json!({"what": "joins", "key": name(key), "rule": rule(id), "first": name(first)}),
            Decision::Decided { rule: id, .. } => decided(decision, &rule(id)),
            Decision::Layer { layer: id, on } => {
                json!({"what": "layer", "layer": layer(id), "on": on})
            }
            Decision::LayerShared { layer: id } => {
                json!({"what": "layer_shared", "layer": layer(id)})
            }
            Decision::Latched { modifier } => {
                json!({"what": "latched", "modifier": name(modifier)})
            }
            Decision::NotLatched { modifier, why } => {
                let why = match why {
                    Ordinary::Used => "used",
                    Ordinary::UsedElsewhere => "used_elsewhere",
                    Ordinary::Held { .. } => "held",
                    Ordinary::PressedAgain => "pressed_again",
                };
                json!({"what": "not_latched", "modifier": name(modifier), "why": why})
            }
            Decision::Outlasts {
                modifier,
                behind,
                on,
            } => json!({"what": "outlasts", "modifier": name(modifier),
                "behind": name(behind), "keyboard": on.0}),
            Decision::Unlatched { modifier, ended } => {
                let why = match ended {
                    Ended::Used => "used",
                    Ended::Cancelled => "cancelled",
                    Ended::PressedAgain => "pressed_again",
                    Ended::TimeUp => "time_up",
                };
                json!({"what": "unlatched", "modifier": name(modifier), "why": why})
            }
        }
    }
}

/// A masked key has no name, as in the cards.
fn name(key: Key) -> &'static str {
    key.name().unwrap_or("•")
}

fn event(what: &str, key: Key, press: bool) -> Value {
    json!({"what": what, "key": name(key), "press": press})
}

fn about(what: &str, key: Key) -> Value {
    json!({"what": what, "key": name(key)})
}

fn alone(key: Key, why: NoChord) -> Value {
    let (why, other) = match why {
        NoChord::TimeUp { .. } => ("time_up", None),
        NoChord::Released(other) => ("released", Some(name(other))),
        NoChord::OtherKey(other) => ("other_key", Some(name(other))),
    };
    json!({"what": "alone", "key": name(key), "why": why, "other": other})
}

fn decided(decision: Decision, rule: &Value) -> Value {
    let Decision::Decided {
        key,
        outcome,
        why,
        after,
        limit,
        ..
    } = decision
    else {
        return Value::Null;
    };
    let outcome = match outcome {
        Outcome::Tap => "tap",
        Outcome::Hold => "hold",
        Outcome::Nothing => "nothing",
    };
    let (why, other) = match why {
        Why::ReleasedEarly => ("released_early", None),
        Why::TimeUp => ("time_up", None),
        Why::OtherKeyTyped(other) => ("other_key_typed", Some(name(other))),
        Why::SameHand(other) => ("same_hand", Some(name(other))),
        Why::JustTyped { .. } => ("just_typed", None),
        Why::TooManyWaiting => ("too_many_waiting", None),
    };
    json!({"what": "decided", "key": name(key), "rule": rule, "outcome": outcome,
        "why": why, "other": other, "after": after, "limit": limit})
}
