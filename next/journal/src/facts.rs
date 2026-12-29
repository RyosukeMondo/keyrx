//! What the engine decided about each key, for programs that show it in their
//! own way. The fields are listed in `docs/rebuild/21-linux-host.md`.
//!
//! There is one list for each card of [`crate::explain`], in the same order:
//! both go by [`Follow`]. `n` counts the facts of all keys in the order they
//! happened, so what was sent in one moment has an order, too.

use std::sync::Arc;

use keyrx_engine::{
    Decision, DeviceId, Ended, Key, Keymap, Micros, NoChord, Ordinary, Outcome, RuleId, Why, NEVER,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::follow::{Follow, Still, Whose};
use crate::recording::{Recording, What};
use crate::replay::Handled;

/// The place of a rule in the keymap: its keyboard block and its number there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct RuleRef {
    pub block: usize,
    pub rule: u32,
}

struct Sorter<'k> {
    keymap: &'k Keymap,
    follow: Follow<'k>,
    /// For each press.
    facts: Vec<Vec<Value>>,
    /// The next number.
    n: u64,
}

/// The decisions about each key of a replayed recording.
#[must_use]
pub fn facts(recording: &Recording, handled: &[Handled], keymap: &Arc<Keymap>) -> Vec<Vec<Value>> {
    let mut sorter = Sorter {
        keymap,
        follow: Follow::new(&recording.engine(keymap), keymap),
        facts: Vec::new(),
        n: 0,
    };
    for call in handled {
        sorter.follow.next_call();
        for &(at, keyboard, decision) in &call.decisions {
            sorter.note(at, keyboard, decision);
        }
        if let Some(What::Unplugged { keyboard }) = call.event.as_ref().map(|e| &e.what) {
            let at = call.event.as_ref().map_or(0, |e| e.at);
            sorter.unplugged(at, DeviceId(*keyboard));
        }
    }
    sorter.facts
}

impl Sorter<'_> {
    fn rule(&self, on: DeviceId, id: RuleId) -> Option<RuleRef> {
        let block = self.follow.block(on)?;
        let rule = id.0;
        Some(RuleRef { block, rule })
    }

    fn note(&mut self, at: Micros, on: DeviceId, decision: Decision) {
        let whose = self.follow.see(at, on, decision);
        self.facts.resize(self.follow.presses.len(), Vec::new());
        // `alone` has them all.
        if matches!(decision, Decision::CouldBegin { .. }) {
            return;
        }
        let mut fact = self.words(on, decision);
        for (name, value) in self.more(on, decision, whose) {
            set(&mut fact, name, value);
        }
        // Both keys of a chord that came too late are told.
        let late = matches!(decision, Decision::TooLate { .. });
        self.add(at, &fact, &[whose.press, whose.other.filter(|_| late)]);
        let to_other = match (decision, whose.still) {
            (Decision::Waits { key, .. }, Some(still)) => {
                let first = match still {
                    Still::WasDown => None,
                    Still::ChordOf(first) => Some(name(first)),
                };
                json!({"what": "still_counts", "key": name(key), "keyboard": on.0,
                    "chord_of": first})
            }
            (Decision::Outlasts { modifier, .. }, _) => {
                json!({"what": "in_time_for", "modifier": name(modifier), "keyboard": on.0})
            }
            _ => return,
        };
        self.add(at, &to_other, &[whose.other]);
    }

    /// Adds one fact to these presses.
    fn add(&mut self, at: Micros, fact: &Value, to: &[Option<usize>]) {
        let mut fact = fact.clone();
        set(&mut fact, "at", json!(at));
        set(&mut fact, "n", json!(self.n));
        self.n += 1;
        for press in to.iter().flatten() {
            if let Some(facts) = self.facts.get_mut(*press) {
                facts.push(fact.clone());
            }
        }
    }

    /// The keyboard is gone: nothing more is decided about its keys.
    fn unplugged(&mut self, at: Micros, on: DeviceId) {
        self.follow.unplugged(at, on);
        let open = self.follow.presses.iter().enumerate();
        let open = open.filter(|(_, p)| p.keyboard == on && p.cut_off);
        let open: Vec<_> = open.map(|(at, _)| Some(at)).collect();
        self.add(at, &json!({"what": "unplugged"}), &open);
    }

    /// What only the decisions before tell.
    fn more(&self, on: DeviceId, decision: Decision, whose: Whose) -> Vec<(&'static str, Value)> {
        let Some(at) = whose.press else {
            return Vec::new();
        };
        let press = self.follow.presses.get(at);
        match (decision, press) {
            (Decision::Waits { press, .. }, _) => {
                let chord = press && self.follow.gathers(whose.other);
                vec![("chord", json!(chord))]
            }
            (Decision::Alone { why, .. }, Some(press)) => {
                let taken = |id: &&RuleId| matches!(why, NoChord::TimeUp { within } if self.follow.was_taken(at, **id, within));
                let taken = press.could_begin.iter().filter(taken);
                let taken = taken.map(|&id| self.rule(on, id));
                let with = press.waited_with.iter().map(|&k| name(k));
                let chords = press.could_begin.iter().map(|&id| self.rule(on, id));
                vec![
                    ("with", with.collect()),
                    ("chords", json!(chords.collect::<Vec<_>>())),
                    ("taken", json!(taken.collect::<Vec<_>>())),
                ]
            }
            (Decision::PassedThrough { .. }, _) => {
                let tap = self.follow.was_tap(at).map(|tap| {
                    let (why, other) = why(tap.why);
                    json!({"key": name(tap.key), "keyboard": tap.keyboard.0, "why": why,
                        "other": other, "rule": self.rule(on, tap.rule), "term": tap.term})
                });
                vec![("was_tap", json!(tap))]
            }
            _ => Vec::new(),
        }
    }

    fn words(&self, on: DeviceId, decision: Decision) -> Value {
        let rule = |id: RuleId| json!(self.rule(on, id));
        let layer = |id: keyrx_engine::LayerId| json!(self.keymap.layers.get(usize::from(id.0)));
        match decision {
            Decision::Input { key, press, .. } => event("input", key, press),
            Decision::Repeat { key } => event("repeat", key, true),
            Decision::Resumes { key, press, .. } => event("resumes", key, press),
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
            Decision::Skipped(skipped) => json!({"what": "skipped", "rule": rule(skipped.rule),
                "term": skipped.term, "unknown": skipped.unknown}),
            Decision::Matched { rule: id } => json!({"what": "matched", "rule": rule(id)}),
            Decision::PassedThrough { key } => about("passed_through", key),
            // Part of `alone`.
            Decision::CouldBegin { key, .. } => about("could_begin", key),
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
                ..
            } => json!({"what": "joins", "key": name(key), "rule": rule(id), "first": name(first)}),
            Decision::TooLate {
                key,
                first,
                rule: id,
                after,
                within,
            } => json!({"what": "too_late", "key": name(key), "first": name(first),
                "rule": rule(id), "after": after, "within": within}),
            Decision::Decided { rule: id, .. } => decided(decision, &rule(id)),
            Decision::Rolled { key, over, .. } => {
                json!({"what": "rolled", "key": name(key), "over": name(over)})
            }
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
                let held = match why {
                    Ordinary::Held { after, limit } => Some((after, limit)),
                    _ => None,
                };
                let why = match why {
                    Ordinary::Used => "used",
                    Ordinary::UsedElsewhere => "used_elsewhere",
                    Ordinary::Held { .. } => "held",
                    Ordinary::PressedAgain => "pressed_again",
                };
                json!({"what": "not_latched", "modifier": name(modifier), "why": why,
                    "after": held.map(|h| h.0), "limit": held.map(|h| h.1)})
            }
            Decision::Outlasts {
                modifier,
                behind,
                on,
                ..
            } => json!({"what": "outlasts", "modifier": name(modifier),
                "behind": name(behind), "keyboard": on.0}),
            Decision::Unlatched {
                modifier, ended, ..
            } => {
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

fn set(fact: &mut Value, field: &str, value: Value) {
    if let Value::Object(fields) = fact {
        fields.insert(field.to_owned(), value);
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

fn alone(key: Key, no_chord: NoChord) -> Value {
    let (why, other) = match no_chord {
        NoChord::TimeUp { .. } => ("time_up", None),
        NoChord::Released(other) => ("released", Some(name(other))),
        NoChord::OtherKey { key, .. } => ("other_key", Some(name(key))),
        NoChord::TooManyWaiting => ("too_many_waiting", None),
    };
    // The keyboard of `other`, if a key that does not fit was pressed.
    let on = match no_chord {
        NoChord::OtherKey { on, .. } => Some(on.0),
        _ => None,
    };
    json!({"what": "alone", "key": name(key), "why": why, "other": other, "keyboard": on})
}

fn decided(decision: Decision, rule: &Value) -> Value {
    let Decision::Decided {
        key,
        outcome,
        why: because,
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
    let just = match because {
        Why::JustTyped { ago, pause } => Some((ago, pause)),
        _ => None,
    };
    let (why, other) = why(because);
    json!({"what": "decided", "key": name(key), "rule": rule, "outcome": outcome,
        "why": why, "other": other, "after": after, "limit": (limit != NEVER).then_some(limit),
        "ago": just.map(|j| j.0), "pause": just.map(|j| j.1)})
}

fn why(why: Why) -> (&'static str, Option<&'static str>) {
    match why {
        Why::ReleasedEarly => ("released_early", None),
        Why::TimeUp => ("time_up", None),
        Why::OtherKeyTyped(other) => ("other_key_typed", Some(name(other))),
        Why::OtherKeyPressed(other) => ("other_key_pressed", Some(name(other))),
        Why::OtherKeyRolled(other) => ("other_key_rolled", Some(name(other))),
        Why::SameHand(other) => ("same_hand", Some(name(other))),
        Why::JustTyped { .. } => ("just_typed", None),
        Why::TooManyWaiting => ("too_many_waiting", None),
    }
}
