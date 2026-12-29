//! "Why did this key come out like that?", key by key.

use keyrx_engine::{Action, Decision, DeviceId, Keymap, Micros, Rule, RuleId};
use serde::Serialize;

use crate::follow::Follow;
use crate::recording::{Event, Recording, What};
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
pub struct Open {
    pub card: Card,
    /// Keys released before this one was decided that still count for it.
    pub still: Vec<String>,
    /// Said after the answer.
    pub remark: Option<String>,
}

pub struct Writer<'k> {
    pub words: Words<'k>,
    /// One press for each card.
    pub follow: Follow<'k>,
    pub cards: Vec<Open>,
    /// The card the current decision belongs to.
    pub current: Option<usize>,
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
    let mut writer = Writer {
        words: Words { keymap, language },
        follow: Follow::new(&engine, keymap),
        cards: Vec::new(),
        current: None,
    };
    for call in handled {
        writer.follow.next_call();
        for &(at, device, decision) in &call.decisions {
            writer.see(at, device, decision);
        }
        if let Some(Event {
            at,
            what: What::Unplugged { keyboard },
        }) = &call.event
        {
            writer.follow.unplugged(*at, DeviceId(*keyboard));
        }
    }
    let Writer {
        words,
        follow,
        cards,
        ..
    } = writer;
    let both = cards.into_iter().zip(follow.presses);
    both.map(|(open, press)| {
        let mut card = open.card;
        card.released = press.released;
        if card.kind == Kind::Undecided {
            card.because = if press.cut_off {
                words.unplugged()
            } else {
                words.undecided()
            };
        }
        if let Some(remark) = open.remark {
            card.because = format!("{} {remark}", card.because);
        }
        card
    })
    .collect()
}

impl<'k> Writer<'k> {
    pub fn rule(&self, device: DeviceId, id: RuleId) -> Option<&'k Rule> {
        self.follow.rule(device, id)
    }

    /// Begins the cards of new presses.
    fn begin(&mut self) {
        for press in self.follow.presses.iter().skip(self.cards.len()) {
            self.cards.push(Open {
                still: Vec::new(),
                remark: None,
                card: Card {
                    key: key_name(press.key),
                    keyboard: press.keyboard.0,
                    pressed: press.pressed,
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
        }
    }

    pub fn step(&mut self, at: Micros, text: String) {
        if let Some(open) = self.now() {
            open.card.steps.push(Step { at, text });
        }
    }

    pub fn now(&mut self) -> Option<&mut Open> {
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
        let whose = self.follow.see(at, device, decision);
        self.begin();
        self.current = whose.press;
        let words = self.words;
        match decision {
            Decision::Waits { .. } | Decision::Resumes { .. } => {
                self.waiting(at, device, decision, whose);
            }
            Decision::Input { press: true, .. }
            | Decision::Chord { .. }
            | Decision::CouldBegin { .. }
            | Decision::ReleasedAsPressed { .. } => {}
            Decision::Input { press: false, .. } => self.step(at, words.released()),
            Decision::Repeat { .. } => self.step(at, words.repeat()),
            Decision::Skipped(skipped) => {
                let Some(rule) = self.rule(device, skipped.rule) else {
                    return;
                };
                self.step(at, words.skipped(rule, skipped));
            }
            Decision::Gathers { within, .. } => self.step(at, words.gathers(within)),
            Decision::Alone { .. } | Decision::Joins { .. } | Decision::TooLate { .. } => {
                self.chord(at, device, decision, whose);
            }
            Decision::Matched { rule } => {
                let Some(rule) = self.rule(device, rule) else {
                    return;
                };
                self.step(at, words.matched(rule));
                self.conclude(Kind::Rule, words.by_rule(rule), Some(rule.line));
                if matches!(rule.action, Action::TapHold { .. }) {
                    self.conclude(Kind::Undecided, words.by_rule(rule), None);
                }
            }
            Decision::PassedThrough { key } if key.name().is_none() => {
                self.conclude(Kind::Hidden, words.hidden(), None);
            }
            Decision::PassedThrough { key } => {
                let because = self.unchanged(device, key);
                self.conclude(Kind::Unchanged, because, None);
            }
            Decision::Decided { .. } => self.decided(at, decision),
            Decision::Rolled { over, .. } => self.rolled(at, over),
            Decision::Layer { layer, on } => self.step(at, words.switched(layer, on)),
            Decision::LayerShared { layer } => self.step(at, words.stays_on(layer)),
            Decision::Latched { modifier } => self.step(at, words.latched(modifier)),
            Decision::NotLatched { modifier, why } => {
                let text = words.not_latched(modifier, why);
                self.step(at, text.clone());
                self.conclude(Kind::Rule, text, None);
            }
            Decision::Outlasts {
                modifier, behind, ..
            } => {
                self.step(at, words.outlasts(modifier, behind));
                self.current = whose.other;
                self.step(at, words.in_time_for(modifier));
            }
            Decision::Unlatched {
                modifier, ended, ..
            } => {
                self.step(at, words.unlatched(modifier, ended));
            }
            Decision::Sent { key, press } => {
                self.step(at, words.sent(key, press));
                if let (Some(open), true) = (self.now(), press) {
                    open.card.sent.push(key_name(key));
                }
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
                self.step(at, text);
            }
        }
    }
}
