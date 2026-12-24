//! "Why did this key come out like that?", key by key.

use keyrx_engine::{Action, Decision, DeviceId, Hold, Key, Keymap, Micros, Rule, RuleId, Term};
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

struct Open<'k> {
    key: Key,
    card: Card,
    latched: Option<Key>,
    /// The rule that applied.
    rule: Option<&'k Rule>,
    /// Rules for this key that did not apply, and the term that did not hold.
    skipped: Vec<(&'k Rule, usize)>,
    /// The card of the undecided key this one had to wait for.
    behind: Option<usize>,
    /// When it was released, if it was still waiting then.
    let_go: Option<Micros>,
}

struct Writer<'k> {
    words: Words<'k>,
    blocks: Vec<Option<usize>>,
    cards: Vec<Open<'k>>,
    /// Keyboards that went away.
    unplugged: Vec<u16>,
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
            rule: None,
            skipped: Vec::new(),
            behind: None,
            let_go: None,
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

    fn now(&mut self) -> Option<&mut Open<'k>> {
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
                    if !press {
                        open.let_go = Some(at);
                    }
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
                if let Some(open) = self.now() {
                    open.card.released = open.let_go.or(Some(at));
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
                self.step(at, text);
                if let Some(open) = self.now() {
                    open.skipped.push((rule, usize::from(term)));
                }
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
            Decision::Unlatched { modifier, ended } => {
                let made = |o: &Open| o.latched == Some(modifier) && o.card.keyboard == device.0;
                self.ending = self.cards.iter().rposition(made);
                self.aside(at, words.unlatched(modifier, ended));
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

    /// Why no rule applied. If the key for the missing layer was down but not
    /// decided when this one was pressed, and then became a tap, that is why.
    fn unchanged(&self) -> String {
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
