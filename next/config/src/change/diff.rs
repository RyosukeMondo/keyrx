//! The changes from one keymap to another.

use std::collections::{BTreeMap, BTreeSet};

use keyrx_engine::{Hand, Key, Keymap, Term, USUAL_CHORD_TIME};

use super::draft::{usual_keyboard, usual_rule, Draft, DraftBlock, Numbered};
use super::order::{steps, Moved};
use super::{Change, Changes, KeyboardIs, Place, RuleIs};
use crate::layers::Layers;

/// What to change in `from` to get `to`; nothing if both do the same.
#[must_use]
pub fn changes(from: &Keymap, to: &Keymap) -> Changes {
    let from = Draft::new(from, Layers::default());
    let to = Draft::new(to, from.layers.clone());
    let mut list = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    for block in from.blocks.iter().chain(&to.blocks) {
        if !names.contains(&block.pattern.as_str()) {
            names.push(&block.pattern);
        }
    }
    let numbers = |draft: &Draft| -> Vec<usize> {
        let number = |b: &DraftBlock| names.iter().position(|n| *n == b.pattern);
        draft.blocks.iter().filter_map(number).collect()
    };
    let name = |at: usize| names.get(at).copied().unwrap_or_default();
    let usual = |seq: &[usize], new: usize| usual_keyboard(seq.iter().map(|&n| name(n)), name(new));
    for moved in steps(&numbers(&from), &numbers(&to), usual) {
        let keyboard = name(moved.item);
        if moved.now.is_none() {
            // It ends as it began: without anything in it.
            within(keyboard, from.block(keyboard), None, &mut list);
        }
        let is = |place: Option<Option<usize>>| {
            place.map(|next| KeyboardIs {
                before: next.map(|n| name(n).to_owned()),
            })
        };
        list.push(Change::Keyboard {
            keyboard: keyboard.to_owned(),
            was: is(moved.was),
            now: is(moved.now),
        });
    }
    for block in &to.blocks {
        let before = from.block(&block.pattern);
        within(&block.pattern, before, Some(block), &mut list);
    }
    Changes {
        layers: to.layers.names(),
        list,
    }
}

/// The changes in one keyboard; `None` is one without anything in it.
fn within(name: &str, from: Option<&DraftBlock>, to: Option<&DraftBlock>, list: &mut Vec<Change>) {
    let keyboard = || name.to_owned();
    let time = |b: Option<&DraftBlock>| b.map_or(USUAL_CHORD_TIME, |b| b.chord_time);
    let (was, now) = (time(from), time(to));
    if was != now {
        list.push(Change::ChordTime {
            keyboard: keyboard(),
            was,
            now,
        });
    }
    let exact = |b: Option<&DraftBlock>| b.is_some_and(|b| b.exact_modifiers);
    let (was, now) = (exact(from), exact(to));
    if was != now {
        list.push(Change::ExactModifiers {
            keyboard: keyboard(),
            was,
            now,
        });
    }
    let hands = |b: Option<&DraftBlock>| -> BTreeMap<Key, Hand> {
        b.into_iter()
            .flat_map(|b| b.hands.iter().copied())
            .collect()
    };
    let (was, now) = (hands(from), hands(to));
    let keys: BTreeSet<&Key> = was.keys().chain(now.keys()).collect();
    for key in keys {
        let (was, now) = (was.get(key).copied(), now.get(key).copied());
        if was != now {
            list.push(Change::Hand {
                keyboard: keyboard(),
                key: *key,
                was,
                now,
            });
        }
    }
    let sets = |b: Option<&DraftBlock>| -> Vec<Vec<Key>> {
        b.map_or_else(Vec::new, |b| b.rules.keys().cloned().collect())
    };
    let all: BTreeSet<Vec<Key>> = sets(from).into_iter().chain(sets(to)).collect();
    for keys in all {
        let tried = |b: Option<&'_ DraftBlock>| -> Vec<Numbered> {
            b.and_then(|b| b.rules.get(&keys))
                .cloned()
                .unwrap_or_default()
        };
        rules(name, &tried(from), &tried(to), list);
    }
}

/// The changes in the rules for the same keys.
fn rules(keyboard: &str, from: &[Numbered], to: &[Numbered], list: &mut Vec<Change>) {
    // All cases, those of `from` first; a case goes by its number.
    let new = to.iter().filter(|r| from.iter().all(|f| f.when != r.when));
    let cases: Vec<&Numbered> = from.iter().chain(new).collect();
    let number = |r: &Numbered| cases.iter().position(|c| c.when == r.when);
    let before: Vec<usize> = (0..from.len()).collect();
    let after: Vec<usize> = to.iter().filter_map(number).collect();
    let when = |n: usize| cases.get(n).map_or(&[][..], |c| &c.rule.when);
    let usual = |seq: &[usize], new: usize| usual_rule(seq.iter().map(|&n| when(n)), when(new));
    let is = |rules: &[Numbered], n: usize, next: Option<usize>| {
        let case = cases.get(n)?;
        let rule = rules.iter().find(|r| r.when == case.when)?;
        Some(RuleIs {
            action: rule.rule.action.clone(),
            before: next.map(|n| when(n).to_vec()),
        })
    };
    let mut push = |n: usize, was: Option<RuleIs>, now: Option<RuleIs>| {
        let Some(case) = cases.get(n) else { return };
        let when: Vec<Term> = case.rule.when.clone();
        let at = Place {
            keyboard: keyboard.to_owned(),
            keys: case.rule.keys().collect(),
            when,
        };
        list.push(Change::Rule { at, was, now });
    };
    let moved = steps(&before, &after, usual);
    for (n, rule) in from.iter().enumerate() {
        let stays = moved.iter().all(|m| m.item != n);
        let other = |r: &&Numbered| r.when == rule.when && r.rule.action != rule.rule.action;
        if stays && to.iter().any(|r| other(&r)) {
            push(n, is(from, n, None), is(to, n, None));
        }
    }
    for Moved { item, was, now } in moved {
        let was = was.and_then(|next| is(from, item, next));
        push(item, was, now.and_then(|next| is(to, item, next)));
    }
}
