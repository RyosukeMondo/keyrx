//! "Why did this key come out like that?", key by key.

use keyrx_engine::{Action, Decision, DeviceId, Ended, Key, Keymap, Micros, Rule, RuleId};
use serde::Serialize;

use crate::recording::{Recording, What};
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
    /// The recording does not say which key it was.
    Hidden,
}

/// One step of the reasoning.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Step {
    pub at: Micros,
    pub text: String,
}

/// A card that is being written.
pub struct Open<'k> {
    pub key: Key,
    pub card: Card,
    pub latched: Option<Key>,
    /// The rule that applied.
    pub rule: Option<&'k Rule>,
    /// Rules for this key that did not apply, and the term that did not hold.
    pub skipped: Vec<(&'k Rule, usize)>,
    /// The card of the undecided key this one had to wait for.
    pub behind: Option<usize>,
    /// When it was released, if it was still waiting then.
    pub let_go: Option<Micros>,
    /// Keys released before this one was decided that still count for it.
    pub still: Vec<Key>,
    pub stage: Stage,
}

impl Open<'_> {
    /// It was handled, but no rule was looked for yet: it waits for a chord.
    pub fn gathers(&self) -> bool {
        self.stage == Stage::Handled && self.card.kind == Kind::Undecided && self.rule.is_none()
    }
}

/// How far a key has come. The same key can be pressed again while it waits,
/// so several cards for it can be open; the oldest is handled first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    /// It stopped waiting, but may have to wait for another key.
    Resumed,
    Handled,
}

pub struct Writer<'k> {
    pub words: Words<'k>,
    pub blocks: Vec<Option<usize>>,
    pub cards: Vec<Open<'k>>,
    /// Keyboards that went away.
    pub unplugged: Vec<u16>,
    /// The card the current decisions belong to.
    pub current: Option<usize>,
    /// The card whose one-shot modifier is being released meanwhile.
    pub ending: Option<usize>,
}

/// Explains every key of a replayed recording, in the order pressed.
#[must_use]
pub fn explain(
    recording: &Recording,
    handled: &[Handled],
    keymap: &Keymap,
    language: Language,
) -> Vec<Card> {
    let engine = recording.engine(&std::sync::Arc::new(keymap.clone()));
    let ids = (0..).map(DeviceId).take(recording.keyboards.len());
    let unplugged = recording.events.iter().filter_map(|e| match e.what {
        What::Unplugged { keyboard } => Some(keyboard),
        _ => None,
    });
    let mut writer = Writer {
        words: Words { keymap, language },
        blocks: ids.map(|id| engine.block_of(id)).collect(),
        cards: Vec::new(),
        unplugged: unplugged.collect(),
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
    let (words, unplugged) = (writer.words, writer.unplugged);
    let cards = writer.cards.into_iter().map(|open| open.card);
    cards
        .map(|mut card| {
            if card.kind == Kind::Undecided {
                card.because = if unplugged.contains(&card.keyboard) {
                    words.unplugged()
                } else {
                    words.undecided()
                };
            }
            card
        })
        .collect()
}

impl<'k> Writer<'k> {
    pub fn rule(&self, device: DeviceId, id: RuleId) -> Option<&'k Rule> {
        let block = self.blocks.get(usize::from(device.0)).copied()??;
        self.words.keymap.blocks.get(block)?.rule(id)
    }

    /// The latest card of a key that is down or waits, for which `is` holds.
    pub fn latest(&self, device: DeviceId, key: Key, is: impl Fn(&Open) -> bool) -> Option<usize> {
        self.cards.iter().rposition(|o| {
            o.key == key && o.card.keyboard == device.0 && o.card.released.is_none() && is(o)
        })
    }

    /// Like [`Writer::latest`], but the oldest one.
    pub fn oldest(&self, device: DeviceId, key: Key, is: impl Fn(&Open) -> bool) -> Option<usize> {
        self.cards.iter().position(|o| {
            o.key == key && o.card.keyboard == device.0 && o.card.released.is_none() && is(o)
        })
    }

    pub fn start(&mut self, at: Micros, device: DeviceId, key: Key) -> usize {
        self.cards.push(Open {
            key,
            latched: None,
            rule: None,
            skipped: Vec::new(),
            behind: None,
            let_go: None,
            still: Vec::new(),
            stage: Stage::Waiting,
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

    pub fn step(&mut self, at: Micros, text: String) {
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

    pub fn now(&mut self) -> Option<&mut Open<'k>> {
        self.cards.get_mut(self.current?)
    }

    pub fn conclude(&mut self, kind: Kind, because: String, line: Option<u32>) {
        if let Some(Open { card, .. }) = self.now() {
            card.kind = kind;
            card.because = because;
            card.line = line.filter(|&l| l > 0).or(card.line);
        }
    }

    fn see(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        let words = self.words;
        match decision {
            Decision::Waits { .. } | Decision::Resumes { .. } => self.waiting(at, device, decision),
            Decision::Input { key, press: true } => {
                let card = self.oldest(device, key, |o| o.stage != Stage::Handled);
                self.current = card.or_else(|| Some(self.start(at, device, key)));
                if let Some(open) = self.now() {
                    open.stage = Stage::Handled;
                }
            }
            Decision::Input { key, press: false } => {
                self.current = self.oldest(device, key, |_| true);
                self.step(at, words.released());
                if let Some(open) = self.now() {
                    open.card.released = open.let_go.or(Some(at));
                }
            }
            Decision::Repeat { key } => {
                self.current = self.latest(device, key, |_| true);
                self.step(at, words.repeat());
            }
            Decision::Skipped { rule, term } => {
                let Some(rule) = self.rule(device, rule) else {
                    return;
                };
                let text = words.skipped(rule, usize::from(term));
                self.step(at, text);
                if let Some(open) = self.now() {
                    open.skipped.push((rule, usize::from(term)));
                }
            }
            Decision::Gathers { within, .. } => self.step(at, words.gathers(within)),
            Decision::Alone { .. } | Decision::Joins { .. } | Decision::Chord { .. } => {
                self.chord(at, device, decision);
            }
            Decision::Matched { rule } => {
                let Some(rule) = self.rule(device, rule) else {
                    return;
                };
                if let Some(open) = self.now() {
                    open.rule = Some(rule);
                }
                self.step(at, words.matched(rule));
                self.conclude(Kind::Rule, words.by_rule(rule), Some(rule.line));
                if matches!(rule.action, Action::TapHold { .. }) {
                    self.conclude(Kind::Undecided, words.by_rule(rule), None);
                }
            }
            Decision::PassedThrough { key } if key.name().is_none() => {
                self.conclude(Kind::Hidden, words.hidden(), None);
            }
            Decision::PassedThrough { .. } => {
                let because = self.unchanged();
                self.conclude(Kind::Unchanged, because, None);
            }
            Decision::Decided { .. } => self.decided(at, device, decision),
            Decision::ReleasedAsPressed { .. } => {}
            Decision::Layer { layer, on } => self.step(at, words.switched(layer, on)),
            Decision::LayerShared { layer } => self.step(at, words.stays_on(layer)),
            Decision::Latched { modifier } => {
                self.step(at, words.latched(modifier));
                if let Some(open) = self.now() {
                    open.latched = Some(modifier);
                }
            }
            Decision::NotLatched { modifier, why } => {
                let text = words.not_latched(modifier, why);
                self.step(at, text.clone());
                self.conclude(Kind::Rule, text, None);
            }
            Decision::Outlasts {
                modifier,
                behind,
                on,
            } => {
                let made = |o: &Open| o.latched == Some(modifier) && o.card.keyboard == device.0;
                self.current = self.cards.iter().rposition(made);
                self.step(at, words.outlasts(modifier, behind));
                self.current = self.latest(on, behind, |o| o.stage == Stage::Handled);
                self.step(at, words.in_time_for(modifier));
            }
            Decision::Unlatched { modifier, ended } => {
                let made = |o: &Open| o.latched == Some(modifier) && o.card.keyboard == device.0;
                self.ending = self.cards.iter().rposition(made);
                self.aside(at, words.unlatched(modifier, ended));
                if ended == Ended::PressedAgain {
                    // Nothing is sent: the key holds the modifier now.
                    self.ending = None;
                }
            }
            Decision::Sent { key, press } => {
                self.aside(at, words.sent(key, press));
                if let (Some(open), true) = (self.now(), press) {
                    open.card.sent.push(key_name(key));
                }
                self.ending = None;
            }
            Decision::Again { key } => self.step(at, words.again(key)),
            Decision::Shared { key, press } => {
                let text = words.shared(key, press);
                if let Some(Open { card, .. }) = self.now().filter(|_| press) {
                    if card.kind == Kind::Unchanged {
                        card.because.clone_from(&text);
                    } else {
                        card.because = format!("{} {text}", card.because);
                    }
                }
                self.aside(at, text);
                self.ending = None;
            }
        }
    }
}
