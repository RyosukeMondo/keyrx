//! Hides what was typed and keeps how it was decided.

use keyrx_engine::{Action, Key, Keymap};

use crate::recording::{Event, Recording};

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

/// Keys that would be written down although they also type a letter or digit,
/// such as home row modifiers. A user is told before saving.
#[must_use]
pub fn telling_keys(keymap: &Keymap) -> Vec<Key> {
    let letter = |k: Key| k.0 <= 0x29;
    let mut keys: Vec<Key> = keymap
        .blocks
        .iter()
        .flat_map(|b| b.rules())
        .filter(|rule| match &rule.action {
            Action::TapHold { tap: Some(tap), .. } => letter(*tap),
            _ => letter(rule.key) && decides(keymap, rule.key),
        })
        .map(|rule| rule.key)
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// Replaces every key that [`decides`] nothing by a number. A number means
/// "one key" from its press to its release and is then used again, so it does
/// not tell whether two presses were the same key.
#[must_use]
pub fn mask(recording: &Recording, keymap: &Keymap) -> Recording {
    let mut down: Vec<Option<(u16, Key)>> = Vec::new();
    let events = recording.events.iter().map(|event| {
        if event.key.0 >= Key::FIRST_MASKED || decides(keymap, event.key) {
            return *event;
        }
        let this = Some((event.keyboard, event.key));
        let slot = down.iter().position(|d| *d == this).unwrap_or_else(|| {
            let free = down.iter().position(Option::is_none);
            free.unwrap_or_else(|| {
                down.push(None);
                down.len() - 1
            })
        });
        if let Some(entry) = down.get_mut(slot) {
            *entry = this.filter(|_| event.press);
        }
        let number = u16::try_from(slot).unwrap_or(0) & 0x0FFF;
        Event {
            key: Key(Key::FIRST_MASKED + number),
            ..*event
        }
    });
    Recording {
        keyboards: recording.keyboards.clone(),
        events: events.collect(),
        masked: true,
    }
}
