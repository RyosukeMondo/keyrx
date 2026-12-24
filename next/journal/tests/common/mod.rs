//! A layout and typing for it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, dead_code)]

use std::sync::Arc;

use keyrx_engine::{Decision, Key, Keymap, Why, KEY_NAMES};
use keyrx_journal::{explain, replay, Card, Event, Language, Recording, What};
use proptest::prelude::*;

pub const LAYOUT: &str = r#"version = 1
[[keyboard]]
match = "*"
[keyboard.keys]
Space = { tap = "Space", hold_layer = "nav" }
CapsLock = { tap = "Escape", hold = "LCtrl" }
F = { tap = "F", hold = "LShift", typing = "ignored" }
RShift = { once = "RShift", within = 900 }
Q = "Quote"
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
H = "Left"
Q = "LShift"
"#;

pub fn layout() -> Arc<Keymap> {
    Arc::new(keyrx_config::parse(LAYOUT).unwrap())
}

pub fn key(name: &str) -> Key {
    Key::from_name(name).unwrap()
}

pub fn event(at: u64, key: Key, press: bool) -> Event {
    let what = What::Key {
        keyboard: 0,
        key,
        press,
    };
    Event { at, what }
}

pub fn cards(recording: &Recording, keymap: &Arc<Keymap>) -> Vec<Card> {
    let handled = replay(recording, keymap);
    explain(recording, &handled, keymap, Language::English)
}

/// `(ms, key, press)`
pub fn typed(events: &[(u64, &str, bool)]) -> Recording {
    let events = events
        .iter()
        .map(|&(ms, name, press)| event(ms * 1000, key(name), press));
    Recording {
        keyboards: vec![vec!["USB Keyboard".into()]],
        events: events.collect(),
        ..Recording::default()
    }
}

/// Typing with at most `most_down` keys down at once.
pub fn recording(most_down: usize) -> impl Strategy<Value = Recording> {
    let used = [
        "Space", "J", "K", "CapsLock", "F", "RShift", "H", "Q", "LShift",
    ];
    let key = prop_oneof![
        prop::sample::select(used.to_vec()).prop_map(key),
        prop::sample::select(KEY_NAMES).prop_map(|(id, _)| Key(id)),
    ];
    prop::collection::vec((0u64..250_000, key), 0..80).prop_map(move |presses| {
        let (mut now, mut down, mut events) = (0, Vec::new(), Vec::new());
        for (wait, key) in presses {
            now += wait;
            let full = down.len() >= most_down;
            let key = if full { down[0] } else { key };
            let at = down.iter().position(|k| *k == key);
            match at {
                Some(at) => drop(down.remove(at)),
                None => down.push(key),
            }
            events.push(event(now, key, at.is_none()));
        }
        Recording {
            keyboards: vec![vec!["k".into()]],
            events,
            ..Recording::default()
        }
    })
}

/// When which tap-hold key became what: the part a masked recording must keep.
pub fn decisions(recording: &Recording, keymap: &Arc<Keymap>) -> Vec<(u64, Decision)> {
    let handled = replay(recording, keymap);
    let all = handled.into_iter().flat_map(|h| h.decisions);
    let kept = all.filter_map(|(at, _, decision)| match decision {
        Decision::Decided {
            key,
            rule,
            outcome,
            after,
            limit,
            ..
        } => {
            // The key that was typed meanwhile is masked: compare without it.
            let why = Why::TimeUp;
            Some((
                at,
                Decision::Decided {
                    key,
                    rule,
                    outcome,
                    why,
                    after,
                    limit,
                },
            ))
        }
        // A key that only types is masked, so its rule is lost with it.
        Decision::Matched { rule } => {
            let rule = keymap.blocks[0].rule(rule)?;
            (!rule.action.only_types()).then_some((at, decision))
        }
        Decision::Layer { .. }
        | Decision::Latched { .. }
        | Decision::Unlatched { .. }
        | Decision::Joins { .. } => Some((at, decision)),
        _ => None,
    });
    kept.collect()
}
