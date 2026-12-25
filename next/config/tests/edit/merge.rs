//! Two sides change the same configuration.

use std::collections::BTreeMap;

use keyrx_config::{apply, changes, edit, parse, rebase, Change, Changes};
use keyrx_engine::{Action, Keymap};
use proptest::prelude::*;

use crate::model::{action, says, when, wished};
use crate::{config, readable, ugly};

/// What a rule is for: keyboard, keys, conditions.
type At = (String, String, String);

fn rules(keymap: &Keymap) -> BTreeMap<At, (String, Action)> {
    let mut all = BTreeMap::new();
    for block in &keymap.blocks {
        for rule in block.rules() {
            let conditions = format!("{:?}", when(&keymap.layers, &rule.when));
            let at = (block.pattern.clone(), crate::model::keys(rule), conditions);
            // The first of two is the one that is used.
            let said = action(&keymap.layers, &rule.action);
            all.entry(at).or_insert((said, rule.action.clone()));
        }
    }
    all
}

fn place(layers: &[String], change: &Change) -> Option<At> {
    let Change::Rule { at, .. } = change else {
        return None;
    };
    let keys: std::collections::BTreeSet<_> = at.keys.iter().collect();
    let conditions = format!("{:?}", when(layers, &at.when));
    Some((at.keyboard.clone(), format!("{keys:?}"), conditions))
}

fn has_options(action: Option<&(String, Action)>) -> bool {
    matches!(
        action,
        Some((_, Action::TapHold { .. } | Action::Once { .. }))
    )
}

/// One key with rules under some conditions, in the order of `picks`.
fn one_key(picks: &[(usize, bool)]) -> Keymap {
    let conditions = [
        "ime = true",
        "language = \"ja\"",
        "ime = true\nlanguage = \"ja\"",
        "app = [\"a\"]",
        "app = [\"a\"]\nime = true",
        "device = \"x\"",
    ];
    let mut text = "version = 1\n[[keyboard]]\nmatch = \"*\"\nkeys.A = \"B\"\n".to_owned();
    let mut seen = Vec::new();
    for &(n, other) in picks {
        if !seen.contains(&n) {
            seen.push(n);
            let to = if other { "C" } else { "D" };
            text += &format!("[[keyboard.when]]\n{}\nkeys.A = \"{to}\"\n", conditions[n]);
        }
    }
    parse(&text).unwrap()
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn both_sides_are_kept(
        mut noise in ugly::noise(),
        mut left in ugly::noise(),
        mut right in ugly::noise(),
    ) {
        let Some((text, base)) = readable(&mut noise) else { return Ok(()) };
        let (mine, theirs) = (wished(&base, &mut left), wished(&base, &mut right));
        let list = changes(&base, &mine);
        let done = rebase(&list, &theirs);
        let count = done.applies.list.len() + done.conflicts.len() + done.already_there.list.len();
        prop_assert_eq!(count, list.list.len());
        let merged = apply(&done.applies, &theirs);
        prop_assert!(merged.is_ok(), "{merged:?}");
        let merged = merged.unwrap();

        let [b, m, t, g] = [&base, &mine, &theirs, &merged].map(rules);
        let fights: Vec<At> = done
            .conflicts
            .iter()
            .filter_map(|c| place(&done.applies.layers, &c.change))
            .collect();
        let there = done.already_there.list.iter();
        let there: Vec<At> = there
            .filter_map(|c| place(&done.already_there.layers, c))
            .collect();
        let mut places: Vec<&At> = b.keys().chain(m.keys()).chain(t.keys()).collect();
        places.sort();
        places.dedup();
        let has = |side: &Keymap, at: &At| side.blocks.iter().any(|b| b.pattern == at.0);
        let went = |at: &At| has(&base, at) && !has(&theirs, at);
        for at in places {
            let said = |side: &BTreeMap<At, (String, Action)>| side.get(at).map(|s| s.0.clone());
            let (b0, m0, t0, g0) = (said(&b), said(&m), said(&t), said(&g));
            let fight = fights.contains(at);
            let story = format!("{at:?}: {b0:?}; mine {m0:?}, theirs {t0:?}, now {g0:?}");
            if m0 == b0 {
                prop_assert!(g0 == t0 && !fight, "theirs is lost at {story}");
            } else if t0 == m0 {
                prop_assert!(g0 == m0 && !fight, "the same twice at {story}");
            } else if t0 == b0 && !went(at) {
                prop_assert!(g0 == m0 && !fight, "mine is lost at {story}");
            } else if fight {
                prop_assert!(g0 == t0, "a conflict that changes something at {story}");
            } else {
                let all = [&b, &m, &t].iter().all(|side| has_options(side.get(at)));
                prop_assert!(all && (g0 != t0 || there.contains(at)), "no conflict at {story}");
            }
        }

        // This side can still win.
        let wins: Vec<Change> = done.conflicts.iter().filter_map(|c| c.mine.clone()).collect();
        let mut all = done.applies.clone();
        all.list.extend(wins.iter().cloned());
        let won = apply(&all, &theirs);
        prop_assert!(won.is_ok(), "{won:?}");
        let w = rules(&won.unwrap());
        for at in wins.iter().filter_map(|c| place(&all.layers, c)) {
            // Options that only the other side changed stay its own.
            if !has_options(w.get(&at)) {
                prop_assert_eq!(w.get(&at).map(|s| &s.0), m.get(&at).map(|s| &s.0));
            }
        }

        // The same in the file that the other side wrote.
        if let Ok(file) = edit(&text, &changes(&base, &theirs)) {
            if let Ok(new) = edit(&file.text, &done.applies) {
                prop_assert_eq!(says(&parse(&new.text).unwrap()), says(&merged));
            }
        }
    }

    #[test]
    fn alone_everything_applies_and_a_second_time_nothing(
        mut noise in ugly::noise(),
        mut left in ugly::noise(),
    ) {
        let Some((_, base)) = readable(&mut noise) else { return Ok(()) };
        let mine = wished(&base, &mut left);
        let list = changes(&base, &mine);
        let first = rebase(&list, &base);
        prop_assert!(first.conflicts.is_empty() && first.already_there.list.is_empty());
        prop_assert_eq!(says(&apply(&first.applies, &base).unwrap()), says(&mine));
        let second = rebase(&list, &mine);
        prop_assert!(second.conflicts.is_empty(), "{:?}", second.conflicts);
        prop_assert_eq!(second.applies, Changes { layers: second.already_there.layers.clone(), list: Vec::new() });
    }

    /// Many orders of the rules for one key.
    #[test]
    fn an_order_becomes_another_and_back(
        from in prop::collection::vec((0..6usize, any::<bool>()), 0..9),
        to in prop::collection::vec((0..6usize, any::<bool>()), 0..9),
    ) {
        let (from, to) = (one_key(&from), one_key(&to));
        let list = changes(&from, &to);
        for change in &list.list {
            let nothing = matches!(change, Change::Rule { was, now, .. } if was == now);
            prop_assert!(!nothing, "{change:?}");
        }
        let there = apply(&list, &from).unwrap();
        prop_assert_eq!(says(&there), says(&to));
        prop_assert_eq!(says(&apply(&list.inverse(), &there).unwrap()), says(&from));
        let again = rebase(&list, &to);
        prop_assert!(again.applies.list.is_empty(), "{:#?}", again.applies);
        prop_assert!(again.conflicts.is_empty());
    }
}
