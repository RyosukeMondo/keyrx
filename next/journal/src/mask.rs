//! Hides what was typed and keeps how it was decided.

use keyrx_engine::{matches_pattern, Action, Hold, Key, Keymap, Rule, Term};

use crate::recording::{Event, Recording, What};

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
/// keys do. A key that only ever types something may not.
fn decides(keymap: &Keymap, key: Key) -> bool {
    let types = |keys: &[Key]| keys.iter().any(|k| !k.is_modifier());
    let mut rules = keymap.blocks.iter().flat_map(|b| b.rules());
    key.is_modifier()
        || rules.any(|rule| {
            rule.key == key
                && match &rule.action {
                    Action::Keys(keys) | Action::Type(keys) => !types(keys),
                    Action::Layer(_)
                    | Action::Toggle(_)
                    | Action::TapHold { .. }
                    | Action::Once { .. } => true,
                }
        })
}

/// Keys that would be written down although pressing them can also type
/// something, such as home row modifiers. A user is told before saving.
#[must_use]
pub fn telling_keys(keymap: &Keymap) -> Vec<Key> {
    let rules = || keymap.blocks.iter().flat_map(|b| b.rules());
    let types = |rule: &Rule| match &rule.action {
        Action::Keys(keys) | Action::Type(keys) => keys.iter().any(|k| !k.is_modifier()),
        Action::TapHold { tap, hold, .. } => {
            tap.is_some_and(|k| !k.is_modifier())
                || matches!(hold, Hold::Key(k) if !k.is_modifier())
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
        .map(|rule| rule.key)
        .filter(|&key| decides(keymap, key))
        .filter(|&key| {
            (!key.is_modifier() && !always(key)) || rules().any(|r| r.key == key && types(r))
        })
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// Replaces every key that [`decides`] nothing by a number. A number means
/// "one key" from its press to its release and is then used again, so it does
/// not tell whether two presses were the same key. Names of keyboards, which
/// can contain a serial number, become the patterns they match.
#[must_use]
pub fn mask(recording: &Recording, keymap: &Keymap) -> Recording {
    let mut numbers = Numbers::default();
    let events = recording.events.iter().map(|event| match event.what {
        What::Key {
            keyboard,
            key,
            press,
        } if key.0 < Key::FIRST_MASKED && !decides(keymap, key) => Event {
            at: event.at,
            what: What::Key {
                keyboard,
                key: numbers.replace(keyboard, key, press),
                press,
            },
        },
        _ => event.clone(),
    });
    let events = events.collect();
    let keyboards = recording.keyboards.iter();
    Recording {
        keyboards: keyboards.map(|names| patterns(names, keymap)).collect(),
        start: recording.start.clone(),
        events,
        masked: true,
    }
}

/// Which masked key has which number now.
#[derive(Default)]
struct Numbers(Vec<Option<(u16, Key)>>);

impl Numbers {
    fn replace(&mut self, keyboard: u16, key: Key, press: bool) -> Key {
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
        let number = u16::try_from(slot).unwrap_or(0) & 0x0FFF;
        Key(Key::FIRST_MASKED + number)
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
    let mut all: Vec<&String> = blocks.map(|b| &b.pattern).chain(asked).collect();
    all.sort_unstable();
    all.dedup();
    let matched = |names: &[String]| -> Vec<String> {
        let hit = |p: &&&String| names.iter().any(|n| matches_pattern(n, p));
        all.iter().filter(hit).map(|&p| p.clone()).collect()
    };
    let masked = matched(names);
    if matched(&masked) == masked {
        masked
    } else {
        names.to_vec()
    }
}
