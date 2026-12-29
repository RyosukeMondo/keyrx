//! What single features promise, for every keymap and every way of typing.
#![allow(clippy::indexing_slicing)]

mod common;

use common::*;
use keyrx_engine::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    /// Typing makes a hold only with a key that is not of the same hand, and a
    /// tap only with one that is, for a rule that asks for the other hand.
    #[test]
    fn only_the_other_hand_makes_a_hold(keymap in keymap(), typed in typed()) {
        let mut notes = Notes::default();
        play(&keymap, &typed, &[], &mut notes);
        let block = &keymap.blocks[0];
        for (_, decision) in &notes.0 {
            let Decision::Decided { key, rule, why, .. } = decision else { continue };
            let Some(Action::TapHold { typing, .. }) = block.rule(*rule).map(|r| &r.action) else {
                return Err(TestCaseError::fail("not a tap-hold rule"));
            };
            let same = |other: &Key| block.hand(*key).same(block.hand(*other));
            match (typing, why) {
                (Typing::OtherHand, Why::OtherKeyTyped(other)) => prop_assert!(!same(other)),
                (Typing::OtherHand, Why::SameHand(other)) => prop_assert!(same(other)),
                (_, Why::SameHand(_)) => return Err(TestCaseError::fail("nobody asked")),
                _ => {}
            }
        }
    }

    /// A tap or a `type` action always makes its keys go down, also one that
    /// is held, and leaves what is held as it was.
    #[test]
    fn whatever_is_typed_arrives(keymap in keymap(), typed in typed()) {
        let keymap = plain(&keymap);
        let mut notes = Notes::default();
        play(&keymap, &typed, &[], &mut notes);
        let notes = notes.0;
        let rule = |id| keymap.blocks[0].rule(id).map(|r| &r.action);
        for (at, (_, decision)) in notes.iter().enumerate() {
            let expected = match decision {
                Decision::Matched { rule: id } => match rule(*id) {
                    Some(Action::Type(keys)) => keys.clone(),
                    _ => continue,
                },
                Decision::Decided { rule: id, outcome: Outcome::Tap, .. } => match rule(*id) {
                    Some(Action::TapHold { tap, .. }) => tap.clone(),
                    _ => continue,
                },
                _ => continue,
            };
            let ours = notes[at + 1..].iter().take_while(|(_, d)| matches!(d,
                Decision::Sent { .. } | Decision::Shared { .. } | Decision::Again { .. }));
            let arrived: Vec<Key> = ours.filter_map(|(_, d)| match d {
                Decision::Sent { key, press: true } => Some(*key),
                Decision::Shared { key, press: true } if key.is_modifier() => Some(*key),
                _ => None,
            }).collect();
            prop_assert_eq!(arrived, expected);
        }
    }

    /// Pressing another key makes a hold at once only where a rule says so, and
    /// where no time makes a hold, none does.
    #[test]
    fn a_hold_comes_the_way_the_rule_says(keymap in keymap(), typed in typed()) {
        let mut notes = Notes::default();
        play(&keymap, &typed, &[], &mut notes);
        for (_, decision) in &notes.0 {
            let Decision::Decided { rule, why, .. } = decision else { continue };
            let rule = keymap.blocks[0].rule(*rule).map(|r| &r.action);
            let Some(Action::TapHold { typing, limit, .. }) = rule else {
                return Err(TestCaseError::fail("not a tap-hold rule"));
            };
            match why {
                Why::OtherKeyPressed(_) | Why::OtherKeyRolled(_) => prop_assert_eq!(*typing, Typing::AtOnce),
                Why::OtherKeyTyped(_) => prop_assert_ne!(*typing, Typing::AtOnce),
                Why::TimeUp => prop_assert_ne!(*limit, NEVER),
                _ => {}
            }
        }
    }

    /// Only a key for a layer that was held is tapped after all, when it is
    /// released, and the key that was pressed after it is then a hold at once.
    #[test]
    fn rolling_over_two_layer_keys_types_the_first(keymap in keymap(), typed in typed()) {
        let mut notes = Notes::default();
        play(&keymap, &typed, &[], &mut notes);
        let notes = notes.0;
        let layer_at_once = |key: Key| keymap.blocks[0].rules().iter().any(|r| r.key == key
            && matches!(r.action, Action::TapHold { hold: Hold::Layer(_), typing: Typing::AtOnce, .. }));
        for (at, (_, decision)) in notes.iter().enumerate() {
            let Decision::Rolled { key, over, .. } = decision else { continue };
            prop_assert!(layer_at_once(*key) && layer_at_once(*over));
            let next = notes[at..].iter().find_map(|(_, d)| match d {
                Decision::Decided { key, outcome, why, .. } => Some((*key, *outcome, *why)),
                _ => None,
            });
            prop_assert_eq!(next, Some((*over, Outcome::Hold, Why::OtherKeyRolled(*key))));
        }
    }

    /// A key is said to repeat exactly when it went down again while it was
    /// down: whoever reads the explanation sees every press once. A press that
    /// a chord used up and that still waits would be told twice.
    #[test]
    fn only_a_repeated_key_is_said_to_repeat(keymap in keymap(), typed in typed()) {
        let mut notes = Notes::default();
        play(&keymap, &typed, &[], &mut notes);
        let (mut down, mut repeated) = (Vec::new(), Vec::new());
        for (_, keyboard, key, press) in events(&typed) {
            let this = (keyboard, key);
            match (press, down.contains(&this)) {
                (true, true) => repeated.push(key),
                (true, false) => down.push(this),
                (false, _) => down.retain(|k| *k != this),
            }
        }
        let said = notes.0.iter().filter_map(|(_, d)| match d {
            Decision::Repeat { key } => Some(*key),
            _ => None,
        });
        prop_assert_eq!(said.collect::<Vec<_>>(), repeated);
    }
}
