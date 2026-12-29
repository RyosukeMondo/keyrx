//! Hides what was typed and keeps how it was decided.

use keyrx_engine::{matches_pattern, Action, Block, Hand, Hold, Key, Keymap, Rule, Term, Typing};

use crate::recording::{Event, Recording, Start, What};

/// What a recording shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reveals {
    /// Only the keys that decide something: tap-hold, layer and one-shot keys
    /// and plain modifiers. Every other key becomes a number.
    DecidingKeys,
    /// Everything that was typed.
    AllKeys,
}

/// Whether a key may be written down: its identity influences what *other*
/// keys do, or it is part of a chord. A key that only ever types something may
/// not.
fn decides(keymap: &Keymap, key: Key) -> bool {
    let mut rules = keymap.blocks.iter().flat_map(|b| b.rules());
    key.is_modifier()
        || rules.any(|rule| {
            let asks = rule.is_chord() || !rule.action.only_types();
            asks && rule.keys().any(|k| k == key)
        })
}

/// Keys that would be written down although pressing them can also type
/// something, such as home row modifiers. A user is told before saving.
#[must_use]
pub fn telling_keys(keymap: &Keymap) -> Vec<Key> {
    let rules = || keymap.blocks.iter().flat_map(|b| b.rules());
    let types = |rule: &Rule| match &rule.action {
        Action::Keys(keys) | Action::Unshifted(keys) | Action::Type(keys) => {
            keys.iter().any(|k| !k.is_modifier())
        }
        Action::TapHold { tap, hold, .. } => {
            tap.iter().any(|k| !k.is_modifier()) || matches!(hold, Hold::Key(k) if !k.is_modifier())
        }
        Action::Layer(_) | Action::Toggle(_) | Action::Once { .. } => false,
    };
    // Without a rule that always applies, a key can type itself.
    let always = |key: Key| {
        let mut blocks = keymap.blocks.iter();
        keymap.blocks.iter().any(|b| b.pattern == "*")
            && blocks.all(|b| b.candidates(key).any(|(_, rule)| rule.when.is_empty()))
    };
    let mut keys: Vec<Key> = rules()
        .flat_map(Rule::keys)
        .filter(|&key| decides(keymap, key))
        .filter(|&key| {
            (!key.is_modifier() && !always(key))
                || rules().any(|r| r.keys().any(|k| k == key) && types(r))
        })
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// Replaces every key that [`decides`] nothing by a number. A number means
/// "one key" from its press to its release and is then used again, so it does
/// not tell whether two presses were the same key. Names of keyboards, which
/// can contain a serial number, become the patterns they match. So do those of
/// applications: what stays is that a rule was for the one in front, and changes
/// no rule asks about are left out.
///
/// If a tap-hold key asks for the other hand, a number also tells the hand of
/// its key: without it the decisions could not be explained.
#[must_use]
pub fn mask(recording: &Recording, keymap: &Keymap) -> Recording {
    let mut numbers = Numbers::default();
    let mut rules = keymap.blocks.iter().flat_map(|b| b.rules());
    let hands = rules.any(|r| {
        let Action::TapHold { typing, .. } = r.action else {
            return false;
        };
        typing == Typing::OtherHand
    });
    // Each keyboard can say for itself which hand types a key.
    let blocks: Vec<Option<&Block>> = recording
        .keyboards
        .iter()
        .map(|names| keymap.blocks.iter().find(|b| b.is_for(names)))
        .collect();
    let hand = |keyboard: u16, key| match blocks.get(usize::from(keyboard)) {
        _ if !hands => Hand::Either,
        Some(Some(block)) => block.hand(key),
        _ => Hand::usual(key),
    };
    let asked = apps(keymap);
    // Without such a rule it is nobody's business either whether it was known.
    let shown = |names: &Option<Vec<String>>| {
        let names = names.as_ref().filter(|_| !asked.is_empty());
        names.map(|names| matched(names, &asked))
    };
    let mut app = shown(&recording.start.app);
    let start = Start {
        app: app.clone(),
        ..recording.start.clone()
    };
    let events = recording
        .events
        .iter()
        .filter_map(|event| match &event.what {
            What::App(names) => {
                let now = shown(names);
                let changes = now != app;
                app.clone_from(&now);
                let what = What::App(now);
                changes.then_some(Event { at: event.at, what })
            }
            &What::Key {
                keyboard,
                key,
                press,
            } if !decides(keymap, key) => Some(Event {
                at: event.at,
                what: What::Key {
                    keyboard,
                    key: Key::masked(numbers.replace(keyboard, key, press), hand(keyboard, key)),
                    press,
                },
            }),
            _ => Some(event.clone()),
        });
    let events = events.collect();
    let keyboards = recording.keyboards.iter();
    Recording {
        keyboards: keyboards.map(|names| patterns(names, keymap)).collect(),
        start,
        events,
        masked: true,
    }
}

/// Which masked key has which number now.
#[derive(Default)]
struct Numbers(Vec<Option<(u16, Key)>>);

impl Numbers {
    fn replace(&mut self, keyboard: u16, key: Key, press: bool) -> u16 {
        let this = Some((keyboard, key));
        let slot = self.0.iter().position(|d| *d == this);
        let slot = slot.or_else(|| self.0.iter().position(Option::is_none));
        let slot = slot.unwrap_or_else(|| {
            self.0.push(None);
            self.0.len() - 1
        });
        if let Some(entry) = self.0.get_mut(slot) {
            *entry = this.filter(|_| press);
        }
        u16::try_from(slot).unwrap_or(0)
    }
}

/// The patterns of `keymap` that match one of `names`, to stand in for them.
/// If they would match differently, the names have to stay.
fn patterns(names: &[String], keymap: &Keymap) -> Vec<String> {
    let blocks = keymap.blocks.iter();
    let asked = blocks.clone().flat_map(|b| b.rules()).flat_map(|r| &r.when);
    let asked = asked.filter_map(|term| match term {
        Term::Device(pattern) => Some(pattern),
        _ => None,
    });
    let all = sorted(blocks.map(|b| &b.pattern).chain(asked).collect());
    let masked = matched(names, &all);
    if matched(&masked, &all) == masked {
        masked
    } else {
        names.to_vec()
    }
}

/// The patterns for applications in the rules of `keymap`.
fn apps(keymap: &Keymap) -> Vec<&String> {
    let terms = keymap.blocks.iter().flat_map(|b| b.rules());
    let terms = terms.flat_map(|r| &r.when);
    let patterns = terms.filter_map(|term| match term {
        Term::App(patterns, _) => Some(patterns),
        _ => None,
    });
    sorted(patterns.flatten().collect())
}

fn sorted(mut patterns: Vec<&String>) -> Vec<&String> {
    patterns.sort_unstable();
    patterns.dedup();
    patterns
}

/// Those of `patterns` that match one of `names`. A pattern matches itself, so
/// they can stand in for the names.
fn matched(names: &[String], patterns: &[&String]) -> Vec<String> {
    let hit = |p: &&&String| names.iter().any(|n| matches_pattern(n, p));
    patterns.iter().filter(hit).map(|&p| p.clone()).collect()
}
