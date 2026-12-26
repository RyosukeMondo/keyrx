//! A recording in words, and as a file. What leaves the process is masked here,
//! each part by the rules it was typed under.

use std::sync::Arc;

use keyrx_engine::{Key, Keymap};
use keyrx_journal::{
    explain, facts::facts, mask, replay_until, telling_keys, Card, Kind, Language, Recording, What,
};
use serde_json::{json, Value};

use crate::load::Loaded;
use crate::orders::{Recorded, Stretch};
use crate::protocol::{Answer, Explained, ExplainedBefore, Fault, FaultKind, RuleRef, SavedBefore};

/// The answer to `why`.
pub fn why(all: &Recorded, all_keys: bool, language: Language) -> Result<Answer, Fault> {
    let first = all.before.first().map_or(&all.now, |(oldest, _)| oldest);
    let since = first.began;
    let part = |stretch: &Stretch, over: bool| {
        let begins = stretch.began.saturating_sub(since);
        explained(stretch, all_keys, language, over).map(|p| Explained { begins, ..p })
    };
    let before = all.before.iter().map(|(stretch, changed)| {
        Ok(ExplainedBefore {
            part: part(stretch, true)?,
            changed_at: stretch.until,
            changed: *changed,
        })
    });
    Ok(Answer::Why {
        before: before.collect::<Result<_, Fault>>()?,
        now: part(&all.now, false)?,
    })
}

/// `over`: other rules came after it.
fn explained(
    stretch: &Stretch,
    all_keys: bool,
    language: Language,
    over: bool,
) -> Result<Explained, Fault> {
    let keymap = keymap(stretch);
    let recording = shown(stretch, all_keys);
    // Not further: a key that still waits is not decided, and one that waited
    // when the rules changed never was.
    let handled = replay_until(&recording, &keymap, stretch.until);
    let mut cards = explain(&recording, &handled, &keymap, language);
    // The same again with numbers for lines tells which rules they are.
    let loaded = stretch.profile.as_ref().map(|p| &p.loaded);
    let (numbered, places) = loaded.map(Loaded::numbered).unwrap_or_default();
    let numbers = explain(&recording, &handled, &numbered, language);
    let place = |number: u32| places.get(number.checked_sub(1)? as usize)?.clone();
    let places = numbers.iter().map(|c| c.line.and_then(place)).collect();
    let ids = ids(&keymap);
    let id = |number: u32| ids.get(number.checked_sub(1)? as usize).copied();
    let rules = numbers.iter().map(|c| c.line.and_then(id)).collect();
    let mut facts = facts(&recording, &handled, &keymap);
    if over {
        cut_off(&mut cards, &mut facts, stretch.until, language);
    }
    let cards: Result<_, _> = cards.iter().map(serde_json::to_value).collect();
    Ok(Explained {
        begins: 0,
        profile: stretch.profile.as_ref().map(|p| p.name.clone()),
        fingerprint: loaded.map(|l| l.fingerprint.clone()).unwrap_or_default(),
        cards: cards.map_err(|e| Fault::new(FaultKind::Files, e.to_string()))?,
        places,
        rules,
        facts,
        in_the_middle: recording.start.in_the_middle,
    })
}

/// Keys that were down when the rules changed: keyrx released them then, and
/// one that still waited is never decided. The engine knows nothing of it.
fn cut_off(cards: &mut [Card], facts: &mut [Vec<Value>], at: u64, language: Language) {
    for (card, facts) in cards.iter_mut().zip(facts) {
        let waited = card.kind == Kind::Undecided;
        // With a keyboard that is pulled out its keys are up.
        if card.released.is_some() && !waited || facts.iter().any(|f| f["what"] == "unplugged") {
            continue;
        }
        facts.push(json!({"at": at, "what": "rules_changed"}));
        if waited {
            card.because = match language {
                Language::English => "Never decided: the rules changed.",
                Language::Japanese => "決まらないまま、ルールが変わりました。",
            }
            .to_owned();
        }
    }
}

/// The answer to `save`.
pub fn save(all: &Recorded, all_keys: bool, confirmed: bool) -> Result<Answer, Fault> {
    let before = all.before.iter().map(|(part, how)| (part, Some(*how)));
    let mut parts: Vec<_> = before.chain([(&all.now, None)]).collect();
    // A file without a key tells nothing.
    while parts.len() > 1 && parts.last().is_some_and(|(p, _)| !has_keys(&p.recording)) {
        parts.pop();
    }
    let telling = parts.iter().flat_map(|(p, _)| telling_keys(&keymap(p)));
    let mut telling: Vec<Key> = telling.collect();
    telling.sort_unstable();
    telling.dedup();
    let names = telling.into_iter().filter_map(Key::name);
    let readable: Vec<String> = names.map(str::to_owned).collect();
    if !confirmed && (all_keys || !readable.is_empty()) {
        return Ok(Answer::Confirm {
            readable,
            everything: all_keys,
        });
    }
    let text = |stretch: &Stretch| {
        let text = shown(stretch, all_keys).to_text();
        text.map_err(|e| Fault::new(FaultKind::Files, e.to_string()))
    };
    let name = |stretch: &Stretch| stretch.profile.as_ref().map(|p| p.name.clone());
    let (last, _) = parts.pop().unwrap_or((&all.now, None));
    let before = parts.into_iter().filter_map(|(p, how)| Some((p, how?)));
    let before = before.map(|(part, changed)| {
        Ok(SavedBefore {
            recording: text(part)?,
            profile: name(part),
            changed,
        })
    });
    Ok(Answer::Saved {
        before: before.collect::<Result<_, Fault>>()?,
        recording: text(last)?,
        profile: name(last),
        masked: !all_keys,
        readable,
    })
}

fn has_keys(recording: &Recording) -> bool {
    let mut events = recording.events.iter();
    events.any(|e| matches!(e.what, What::Key { .. }))
}

fn keymap(stretch: &Stretch) -> Arc<Keymap> {
    let profile = stretch.profile.as_ref();
    profile.map_or_else(Arc::default, |p| Arc::clone(&p.loaded.keymap))
}

fn shown(stretch: &Stretch, all_keys: bool) -> Recording {
    if all_keys {
        stretch.recording.clone()
    } else {
        mask(&stretch.recording, &keymap(stretch))
    }
}

/// The rules in the order of their numbers, see [`Loaded::numbered`].
fn ids(keymap: &Keymap) -> Vec<RuleRef> {
    let of = |(block, rules): (usize, &keyrx_engine::Block)| {
        let ids = (0..).zip(rules.rules());
        let ids = ids.map(move |(rule, _)| RuleRef { block, rule });
        ids.collect::<Vec<_>>()
    };
    keymap.blocks.iter().enumerate().flat_map(of).collect()
}
