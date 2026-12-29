//! What must hold for every keymap and every way of typing.
#![allow(clippy::indexing_slicing)]

mod common;

use common::*;
use keyrx_engine::*;
use proptest::prelude::*;

/// Longer than any pause a made-up rule asks for.
const PAUSE: Micros = 300;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    /// How often, and how late, the host calls `advance` changes nothing.
    #[test]
    fn the_timer_of_the_host_does_not_matter(
        keymap in keymap(),
        mut typed in typed(),
        ticks in prop::collection::vec(0u64..12_000, 0..40),
    ) {
        // A tick may not come before an event that is told late.
        for (.., odd) in &mut typed {
            if *odd == Odd::Late { *odd = Odd::No }
        }
        let play = |ticks| play(&keymap, &typed, ticks, &mut Notes::default()).0;
        prop_assert_eq!(play(&[]), play(&ticks));
    }

    /// An event told late counts as happening now.
    #[test]
    fn time_does_not_go_back(keymap in keymap(), typed in typed()) {
        let (mut plain, mut late) = (engine(&keymap), engine(&keymap));
        let (mut a, mut b, mut latest) = (Vec::new(), Vec::new(), 0);
        for (at, keyboard, key, press) in events(&typed) {
            latest = at.max(latest);
            plain.0.key(latest, plain.1[keyboard], key, press, &mut a, &mut Silent);
            late.0.key(at, late.1[keyboard], key, press, &mut b, &mut Silent);
        }
        prop_assert_eq!(a, b);
    }

    /// When every key is up, nothing is held and no layer is stuck.
    #[test]
    fn nothing_stays_down(keymap in keymap(), typed in typed()) {
        let (out, mut engine) = play(&keymap, &typed, &[], &mut Notes::default());
        let endless = |r: &Rule| matches!(r.action, Action::Once { timeout: 0, .. });
        let toggles = |r: &Rule| matches!(r.action, Action::Toggle(_));
        let rules = keymap.blocks[0].rules();
        let down = left_down(&out);
        prop_assert!(down.is_ok(), "{:?} twice", down);
        let mut held: Vec<Key> = engine.held().collect();
        held.sort_unstable();
        let mut down = down.unwrap_or_default();
        down.sort_unstable();
        prop_assert_eq!(&held, &down, "the engine knows what the computer sees");
        prop_assert!(held.is_empty() || rules.iter().any(endless));
        prop_assert!(engine.layers_on().count() == 0 || rules.iter().any(toggles));
        // One-shot modifiers without a limit end with the keyboard.
        let mut last = Vec::new();
        for device in [DeviceId(0), DeviceId(1)] {
            engine.detach(0, device, &mut last, &mut Silent);
        }
        engine.advance(engine.now() + PAUSE, &mut last, &mut Silent);
        prop_assert_eq!(engine.held().count(), 0);
        prop_assert!(engine.at_rest());
    }

    /// A keyboard unplugged in the middle of typing leaves nothing behind.
    #[test]
    fn unplugging_leaves_nothing_behind(keymap in keymap(), typed in typed()) {
        let (mut engine, keyboards) = engine(&keymap);
        let mut out = Vec::new();
        for (at, keyboard, key, press) in events(&typed) {
            if press {
                engine.key(at, keyboards[keyboard], key, press, &mut out, &mut Silent);
            }
        }
        for device in keyboards {
            engine.detach(20_000, device, &mut out, &mut Silent);
        }
        engine.advance(engine.now() + PAUSE, &mut out, &mut Silent);
        prop_assert_eq!(left_down(&out), Ok(Vec::new()));
        prop_assert!(engine.at_rest());
        let toggles = |r: &Rule| matches!(r.action, Action::Toggle(_));
        prop_assert!(engine.layers_on().count() == 0 || keymap.blocks[0].rules().iter().any(toggles));
    }

    /// Unplugging the keyboard of an undecided key lets the others go on at once.
    #[test]
    fn unplugging_leaves_nobody_waiting(keymap in keymap(), typed in typed(), last in 0u64..5) {
        let (mut engine, keyboards) = engine(&keymap);
        let mut notes = Notes::default();
        let (mut out, mut now) = (Vec::new(), 0);
        for (at, keyboard, key, press) in events(&typed) {
            engine.key(at, keyboards[keyboard], key, press, &mut out, &mut notes);
            now = at.max(now);
        }
        // Two keys at once: the second may wait for the first.
        engine.key(now, keyboards[0], Key(0), true, &mut out, &mut notes);
        engine.key(now + last, keyboards[1], Key(1), true, &mut out, &mut notes);
        engine.detach(now + last, keyboards[0], &mut out, &mut notes);
        let pressed = |d: &Decision| matches!(d, Decision::Input { key: Key(1), press: true, .. });
        let handled = notes.0.iter().rev().find(|(d, n)| *d == keyboards[1] && pressed(n));
        prop_assert!(handled.is_some());
        engine.key(now + last, keyboards[1], Key(1), false, &mut out, &mut notes);
        engine.detach(now + last, keyboards[1], &mut out, &mut notes);
        engine.advance(now + last + PAUSE, &mut out, &mut notes);
        prop_assert!(engine.at_rest());
        prop_assert_eq!(left_down(&out), Ok(Vec::new()));
    }

    /// A release ends what its press began, in reverse, and does nothing else,
    /// whatever the layers are by then; rolling over two layer keys is typing.
    #[test]
    fn a_release_only_ends_what_its_press_began(keymap in keymap(), typed in typed()) {
        let keymap = plain(&keymap);
        let mut notes = Notes::default();
        play(&keymap, &typed, &[], &mut notes);
        let notes = notes.0;
        let mut pressed: Vec<(DeviceId, Key, Vec<Key>)> = Vec::new();
        for (at, (device, decision)) in notes.iter().enumerate() {
            let rest = &notes[at + 1..];
            match decision {
                Decision::Input { key, press: true, .. } | Decision::Alone { key, .. } => {
                    if matches!(rest.first(), Some((_, Decision::Repeat { .. }))) { continue }
                    pressed.retain(|(d, k, _)| (d, k) != (device, key));
                    let unlatched = |d: &Decision| matches!(d, Decision::Unlatched { .. });
                    if rest.iter().take_while(|(_, d)| !matches!(d, Decision::Input { .. })).any(|(_, d)| unlatched(d)) { continue }
                    let still_down = sent(rest).into_iter().filter(|(_, p)| *p).map(|(k, _)| k);
                    pressed.push((*device, *key, still_down.collect()));
                }
                Decision::ReleasedAsPressed { key, rule } => {
                    let rule = rule.and_then(|r| keymap.blocks[0].rule(r));
                    // A chord ends with the first of its keys: `tests/chords.rs`.
                    if rule.is_some_and(Rule::is_chord) { continue }
                    let action = rule.map(|r| &r.action);
                    let nothing = match action {
                        None | Some(Action::Keys(_)) => false,
                        Some(Action::Type(_) | Action::Toggle(_) | Action::Layer(_)) => true,
                        Some(_) => continue,
                    };
                    if at > 0 && matches!(notes[at - 1].1, Decision::Rolled { .. }) { continue }
                    let ended = sent(rest);
                    if nothing {
                        prop_assert_eq!(ended, vec![]);
                    } else if let Some((.., keys)) = pressed.iter().find(|(d, k, _)| (d, k) == (device, key)) {
                        let expected: Vec<_> = keys.iter().rev().map(|k| (*k, false)).collect();
                        prop_assert_eq!(ended, expected);
                    }
                }
                _ => {}
            }
        }
    }
}
