//! Modifiers of combinations: exact ones, and keys sent without Shift.
#![allow(clippy::indexing_slicing)]

use std::collections::BTreeSet;
use std::sync::Arc;

use keyrx_engine::*;
use proptest::prelude::*;

const SHIFT: Key = Key(0x100);
const CTRL: Key = Key(0x102);
const ALT: Key = Key(0x104);
const HELD: [Key; 3] = [SHIFT, CTRL, ALT];
/// What letters send: each letter has an output of its own.
const LETTERS: u16 = 6;
const OUT: u16 = 0x230;

fn letters() -> impl Strategy<Value = Vec<Action>> {
    let some = prop::sample::subsequence(HELD.to_vec(), 0..3);
    let one = (some, any::<bool>()).prop_map(|(modifiers, unshifted)| (modifiers, unshifted));
    prop::collection::vec(one, usize::from(LETTERS)).prop_map(|all| {
        let action = |(at, (mut keys, unshifted)): (u16, (Vec<Key>, bool))| {
            if unshifted {
                keys.retain(|m| *m != SHIFT);
                keys.push(Key(OUT + at));
                return Action::Unshifted(keys);
            }
            keys.push(Key(OUT + at));
            Action::Keys(keys)
        };
        (0..).zip(all).map(action).collect()
    })
}

fn keymap(actions: &[Action]) -> Arc<Keymap> {
    let rule = |(key, action): (u16, &Action)| Rule {
        key: Key(key),
        with: Vec::new(),
        when: Vec::new(),
        action: action.clone(),
        line: 0,
    };
    let rules = (0..).zip(actions).map(rule).collect();
    Arc::new(Keymap {
        blocks: vec![Block::new("*".into(), rules).with_exact_modifiers(true)],
        layers: Vec::new(),
    })
}

/// Letters sent and the modifiers that were down for them.
fn seen(out: &[Emit]) -> Vec<(Key, BTreeSet<Key>)> {
    let (mut down, mut seen) = (BTreeSet::new(), Vec::new());
    for Emit { key, press } in out {
        match (key.is_modifier(), press) {
            (true, true) => drop(down.insert(*key)),
            (true, false) => drop(down.remove(key)),
            (false, true) => seen.push((*key, down.clone())),
            (false, false) => {}
        }
    }
    seen
}

fn typing() -> impl Strategy<Value = Vec<Key>> {
    let key = prop_oneof![
        (0..LETTERS).prop_map(Key),
        prop::sample::select(HELD.to_vec())
    ];
    prop::collection::vec(key, 0..40)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    /// However keys overlap, each is sent with exactly the modifiers of its own
    /// combination and those the user holds, and nothing stays down.
    #[test]
    fn every_key_has_exactly_its_modifiers(actions in letters(), typing in typing()) {
        let mut engine = Engine::new(keymap(&actions));
        let keyboard = engine.attach(vec!["k".into()]);
        let (mut out, mut expected) = (Vec::new(), Vec::new());
        let mut down: Vec<Key> = Vec::new();
        let mut now = 0;
        let up = typing.len();
        for (nth, key) in typing.into_iter().chain((0..LETTERS).map(Key)).chain(HELD).enumerate() {
            now += 1;
            let was = down.iter().position(|k| *k == key);
            if nth >= up && was.is_none() { continue }
            match was {
                Some(at) => drop(down.remove(at)),
                None => down.push(key),
            }
            engine.key(now, keyboard, key, was.is_none(), &mut out, &mut Silent);
            if key.is_modifier() || was.is_some() { continue }
            let mut with: BTreeSet<Key> = down.iter().copied().filter(|k| k.is_modifier()).collect();
            match &actions[usize::from(key.0)] {
                Action::Keys(keys) => with.extend(keys.iter().filter(|k| k.is_modifier())),
                Action::Unshifted(keys) => {
                    with.remove(&SHIFT);
                    with.extend(keys.iter().filter(|k| k.is_modifier()));
                }
                _ => unreachable!(),
            }
            expected.push((Key(OUT + key.0), with));
        }
        prop_assert_eq!(seen(&out), expected);
        prop_assert_eq!(engine.held().count(), 0);
        prop_assert!(engine.at_rest());
    }
}

/// `(key, down)` typed one after another, and what is sent.
fn sent(keymap: Keymap, typed: &[(Key, bool)]) -> Vec<(Key, bool)> {
    let mut engine = Engine::new(Arc::new(keymap));
    let keyboard = engine.attach(vec!["k".into()]);
    let mut out = Vec::new();
    for (at, &(key, press)) in (0..).zip(typed) {
        engine.key(at, keyboard, key, press, &mut out, &mut Silent);
    }
    out.into_iter().map(|e| (e.key, e.press)).collect()
}

/// While the layer key is down, Alt stays down between two presses of Alt+Tab:
/// windows go on being switched.
#[test]
fn a_combination_pressed_again_keeps_its_modifier() {
    let (layer_key, key, tab) = (Key(1), Key(2), Key(0x203));
    let layer = LayerId(0);
    let rule = |key, action| Rule {
        key,
        with: Vec::new(),
        when: Vec::new(),
        action,
        line: 0,
    };
    let rules = vec![
        rule(layer_key, Action::Layer(layer)),
        rule(key, Action::Keys(vec![ALT, tab])),
    ];
    let keymap = Keymap {
        blocks: vec![Block::new("*".into(), rules).with_exact_modifiers(true)],
        layers: vec!["one".into()],
    };
    let typed = [
        (layer_key, true),
        (key, true),
        (key, false),
        (key, true),
        (key, false),
        (layer_key, false),
    ];
    let expected = [
        (ALT, true),
        (tab, true),
        (tab, false),
        (tab, true),
        (tab, false),
        (ALT, false),
    ];
    assert_eq!(sent(keymap, &typed), expected);
}

/// A condition on a held modifier is for the one the user holds, not for that
/// of a combination which is still down.
#[test]
fn a_held_modifier_is_the_users() {
    let (combination, key) = (Key(1), Key(2));
    let (plain, with_ctrl) = (Key(0x20), Key(0x21));
    let rule = |key, when, to: &[Key]| Rule {
        key,
        with: Vec::new(),
        when,
        action: Action::Keys(to.to_vec()),
        line: 0,
    };
    for exact in [false, true] {
        let rules = vec![
            rule(combination, Vec::new(), &[CTRL, Key(3)]),
            rule(key, vec![Term::Held(Modifier::Ctrl, true)], &[with_ctrl]),
            rule(key, Vec::new(), &[plain]),
        ];
        let keymap = Keymap {
            blocks: vec![Block::new("*".into(), rules).with_exact_modifiers(exact)],
            layers: Vec::new(),
        };
        let typed = |first| [(first, true), (key, true), (key, false), (first, false)];
        let after = |first| {
            let sent = sent(keymap.clone(), &typed(first));
            [plain, with_ctrl].map(|k| sent.contains(&(k, true)))
        };
        assert_eq!(after(combination), [true, false], "exact: {exact}");
        assert_eq!(after(Key(0x103)), [false, true], "exact: {exact}");
    }
}

/// A temporary Ctrl+Shift can itself be a shortcut. Looking only at
/// modifiers on letter presses misses the order at both transitions.
#[test]
fn exchanging_shift_for_ctrl_or_alt_never_presses_both() {
    let (a, b) = (Key(0), Key(1));
    for (modifier, overlap) in [(CTRL, false), (CTRL, true), (ALT, false), (ALT, true)] {
        let map = keymap(&[Action::Unshifted(vec![modifier, a])]);
        let mut typed = vec![(SHIFT, true), (a, true)];
        if !overlap {
            typed.push((a, false));
        }
        typed.extend([(b, true), (b, false)]);
        if overlap {
            typed.push((a, false));
        }
        typed.push((SHIFT, false));
        let keys = sent((*map).clone(), &typed);
        let modifiers: Vec<_> = keys.into_iter().filter(|(k, _)| k.is_modifier()).collect();
        assert_eq!(
            modifiers,
            [
                (SHIFT, true),
                (SHIFT, false),
                (modifier, true),
                (modifier, false),
                (SHIFT, true),
                (SHIFT, false)
            ]
        );
    }
}
