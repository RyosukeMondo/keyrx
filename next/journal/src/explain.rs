//! "Why did this key come out like that?", key by key.

use keyrx_engine::{Decision, DeviceId, Key, Keymap, Micros, Rule, RuleId};
use serde::Serialize;

use crate::recording::Recording;
use crate::replay::Handled;
use crate::words::{key as key_name, Language, Words};

/// One key, from press to release: what it did and why.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Card {
    pub key: String,
    pub keyboard: u16,
    /// Microseconds since the start of the recording.
    pub pressed: Micros,
    pub released: Option<Micros>,
    /// How long it waited for another key to be decided.
    pub waited: Micros,
    pub kind: Kind,
    /// The tap-hold limit it was judged by.
    pub limit: Option<Micros>,
    /// The answer in one sentence.
    pub because: String,
    /// Line of the rule in the configuration file.
    pub line: Option<u32>,
    /// Keys the computer got because of it, such as `Left`.
    pub sent: Vec<String>,
    pub steps: Vec<Step>,
}

/// What became of a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// It is still waiting, or the recording ends before it was decided.
    Undecided,
    Tap,
    Hold,
    /// Tapped, without a tap key.
    Nothing,
    /// An ordinary rule applied.
    Rule,
    /// No rule applied.
    Unchanged,
}

/// One step of the reasoning.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Step {
    pub at: Micros,
    pub text: String,
}

struct Open {
    key: Key,
    card: Card,
    latched: Option<Key>,
    /// The last rule that was for this key but did not apply.
    skipped: Option<String>,
    /// The card of the undecided key this one had to wait for.
    behind: Option<usize>,
}

struct Writer<'k> {
    words: Words<'k>,
    blocks: Vec<Option<usize>>,
    cards: Vec<Open>,
    /// The card the current decisions belong to.
    current: Option<usize>,
    /// The card whose one-shot modifier is being released meanwhile.
    ending: Option<usize>,
}

/// Explains every key of a replayed recording, in the order pressed.
#[must_use]
pub fn explain(
    recording: &Recording,
    handled: &[Handled],
    keymap: &Keymap,
    language: Language,
) -> Vec<Card> {
    let mut engine = keyrx_engine::Engine::new(std::sync::Arc::new(keymap.clone()));
    let ids = recording.keyboards.iter().map(|k| engine.attach(k.clone()));
    let ids: Vec<DeviceId> = ids.collect();
    let mut writer = Writer {
        words: Words { keymap, language },
        blocks: ids.into_iter().map(|id| engine.block_of(id)).collect(),
        cards: Vec::new(),
        current: None,
        ending: None,
    };
    for call in handled {
        writer.current = None;
        writer.ending = None;
        for &(at, device, decision) in &call.decisions {
            writer.see(at, device, decision);
        }
    }
    let undecided = writer.words.undecided();
    let cards = writer.cards.into_iter().map(|open| open.card);
    cards
        .map(|mut card| {
            if card.kind == Kind::Undecided {
                undecided.clone_into(&mut card.because);
            }
            card
        })
        .collect()
}

impl<'k> Writer<'k> {
    fn rule(&self, device: DeviceId, id: RuleId) -> Option<&'k Rule> {
        let block = self.blocks.get(usize::from(device.0)).copied()??;
        self.words.keymap.blocks.get(block)?.rule(id)
    }

    /// The latest card of a key that was not released yet.
    fn open(&self, device: DeviceId, key: Key) -> Option<usize> {
        let is =
            |o: &Open| o.key == key && o.card.keyboard == device.0 && o.card.released.is_none();
        self.cards.iter().rposition(is)
    }

    fn start(&mut self, at: Micros, device: DeviceId, key: Key) -> usize {
        self.cards.push(Open {
            key,
            latched: None,
            skipped: None,
            behind: None,
            card: Card {
                key: key_name(key),
                keyboard: device.0,
                pressed: at,
                released: None,
                waited: 0,
                limit: None,
                kind: Kind::Undecided,
                because: String::new(),
                line: None,
                sent: Vec::new(),
                steps: Vec::new(),
            },
        });
        self.cards.len() - 1
    }

    fn step(&mut self, at: Micros, text: String) {
        if let Some(open) = self.now() {
            open.card.steps.push(Step { at, text });
        }
    }

    /// A step of the ending one-shot key if there is one, else of the current.
    fn aside(&mut self, at: Micros, text: String) {
        match self.ending.and_then(|at| self.cards.get_mut(at)) {
            Some(open) => {
                open.latched = None;
                open.card.steps.push(Step { at, text });
            }
            None => self.step(at, text),
        }
    }

    fn now(&mut self) -> Option<&mut Open> {
        self.cards.get_mut(self.current?)
    }

    fn conclude(&mut self, kind: Kind, because: String, line: Option<u32>) {
        if let Some(Open { card, .. }) = self.now() {
            card.kind = kind;
            card.because = because;
            card.line = line.filter(|&l| l > 0).or(card.line);
        }
    }

    fn see(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        let words = self.words;
        match decision {
            Decision::Waits { key, press, behind } => {
                // A resumed key can have to wait again.
                self.current = match self.open(device, key) {
                    Some(open) => Some(open),
                    None => Some(self.start(at, device, key)),
                };
                let first = self.open(device, behind);
                if let Some(open) = self.now() {
                    open.behind = first.or(open.behind);
                }
                self.step(at, words.waits(press, behind));
            }
            Decision::Resumes { key, .. } => {
                self.current = self.open(device, key);
                if let Some(Open { card, .. }) = self.now() {
                    card.waited = at.saturating_sub(card.pressed);
                }
                self.step(at, words.resumes());
            }
            Decision::Input { key, press: true } => {
                self.current = self.open(device, key);
                if self.current.is_none() {
                    self.current = Some(self.start(at, device, key));
                }
            }
            Decision::Input { key, press: false } => {
                self.current = self.open(device, key);
                self.step(at, words.released());
                if let Some(Open { card, .. }) = self.now() {
                    card.released = Some(at);
                }
            }
            Decision::Repeat { key } => {
                self.current = self.open(device, key);
                self.step(at, words.repeat());
            }
            Decision::Skipped { rule, term } => {
                let Some(rule) = self.rule(device, rule) else {
                    return;
                };
                let text = words.skipped(rule, usize::from(term));
                self.step(at, text.clone());
                if let Some(open) = self.now() {
                    open.skipped = Some(text);
                }
            }
            Decision::Matched { rule } => {
                let Some(rule) = self.rule(device, rule) else {
                    return;
                };
                self.step(at, words.matched(rule));
                self.conclude(Kind::Rule, words.by_rule(rule), Some(rule.line));
                if matches!(rule.action, keyrx_engine::Action::TapHold { .. }) {
                    self.conclude(Kind::Undecided, words.by_rule(rule), None);
                }
            }
            Decision::PassedThrough { .. } => {
                let skipped = self.now().and_then(|open| open.skipped.clone());
                let mut because = words.unchanged(skipped.as_deref());
                if skipped.is_some() {
                    because.push_str(&self.too_early());
                }
                self.conclude(Kind::Unchanged, because, None);
            }
            Decision::Decided { .. } => self.decided(at, device, decision),
            Decision::ReleasedAsPressed { .. } => {}
            Decision::Layer { layer, on } => self.step(at, words.switched(layer, on)),
            Decision::Latched { modifier } => {
                self.step(at, words.latched(modifier, true));
                if let Some(open) = self.now() {
                    open.latched = Some(modifier);
                }
            }
            Decision::Unlatched { modifier } => {
                let made = |o: &Open| o.latched == Some(modifier);
                self.ending = self.cards.iter().rposition(made);
                self.aside(at, words.latched(modifier, false));
            }
            Decision::Sent { key, press } => {
                self.aside(at, words.sent(key, press));
                if let (Some(open), true) = (self.now(), press) {
                    open.card.sent.push(key_name(key));
                }
                self.ending = None;
            }
            Decision::Shared { key, press } => {
                self.aside(at, words.shared(key, press));
                self.ending = None;
            }
        }
    }

    /// Why a rule did not apply although its layer key was down: that key was
    /// not decided when this one was pressed, and then became a tap.
    fn too_early(&mut self) -> String {
        let behind = self.now().and_then(|open| open.behind);
        match behind.and_then(|at| self.cards.get(at)) {
            Some(Open { key, card, .. }) if card.kind == Kind::Tap => self.words.too_early(*key),
            _ => String::new(),
        }
    }

    fn decided(&mut self, at: Micros, device: DeviceId, decision: Decision) {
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
        // Its card may be closed already: the release is handled first.
        let is = |o: &Open| o.key == key && o.card.keyboard == device.0;
        self.current = self.cards.iter().rposition(is);
        let text = self.words.decided(outcome, why, after, limit);
        self.step(at, text.clone());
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
