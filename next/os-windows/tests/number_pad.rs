//! Shift with the number pad, while `NumLock` is on: as without keyrx.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{place, Bench};
use keyrx_os_windows::fake::{Pc, Seen};
use proptest::prelude::*;

const KEYS: [&str; 5] = ["LShift", "Numpad4", "Numpad8", "A", "RShift"];

/// What the programs see of these keys, each pressed if it is up and released
/// if it is down. In the end all are up.
fn hands(steps: &[usize], key: &mut dyn FnMut(&str, bool)) {
    let mut down = [false; KEYS.len()];
    for step in steps {
        down[*step] = !down[*step];
        key(KEYS[*step], down[*step]);
    }
    for (name, _) in KEYS.iter().zip(down).filter(|(_, down)| *down) {
        key(name, false);
    }
}

fn without(steps: &[usize]) -> Vec<Seen> {
    let pc = Pc::default();
    pc.num_lock_on();
    hands(steps, &mut |name, down| pc.key(place(name), down));
    pc.seen()
}

fn with(steps: &[usize]) -> (Bench, Vec<Seen>) {
    let mut b = Bench::new("F1 = \"F2\"");
    b.pc.num_lock_on();
    hands(steps, &mut |name, down| b.key(name, down));
    let seen = b.pc.seen();
    (b, seen)
}

#[test]
fn shift_and_four_is_a_plain_arrow() {
    let shift = place("LShift");
    let (_, seen) = with(&[0, 1, 1, 1, 1, 3]);
    let (left, digit) = ((vec![], place("Numpad4"), 0x25), &seen[2]);
    assert_eq!(seen[..2], [left.clone(), left]);
    assert_eq!((&digit.0, digit.1), (&vec![shift], place("A")));
    assert_eq!(seen, without(&[0, 1, 1, 1, 1, 3]));
}

/// Rules can take the key of the number pad away, or give one.
#[test]
fn rules_for_the_number_pad_keep_shift() {
    let mut b = Bench::new("Numpad7 = \"X\"\nA = \"Numpad4\"\nNumpad8 = \"Numpad4\"");
    b.pc.num_lock_on();
    b.key("LShift", true);
    for (key, shifts) in [("Numpad7", 1), ("A", 0), ("Numpad8", 0), ("Numpad7", 1)] {
        b.key(key, true);
        b.key(key, false);
        assert_eq!(b.pc.seen()[0].0.len(), shifts, "{key}");
        assert_eq!(b.pc.held(), [place("LShift")], "{key}");
    }
    b.key("LShift", false);
    assert!(b.pc.held().is_empty());
}

const SPACE: &str = "A = \"B\"\nSpace = { tap = \"Space\", hold = \"LShift\", after = 200 }";

/// Typed while Space is held; `+4 -4` is the key of the number pad, `300` waits.
fn round(b: &mut Bench, keys: &str) {
    for step in keys.split(' ') {
        // `+4` is a number for `parse`, too.
        if !step.starts_with(['+', '-']) {
            b.pass(step.parse::<u64>().unwrap() * 1_000);
            continue;
        }
        let name = match &step[1..] {
            "4" => "Numpad4",
            "7" => "Numpad7",
            other => other,
        };
        b.key(name, step.starts_with('+'));
        b.pass(60_000);
    }
}

/// Each of these left Shift down for ever, some of them in real Windows, too.
#[test]
fn shift_from_a_rule_ends_after_the_number_pad() {
    for keys in [
        "+Space +4 -4 -Space",
        "+Space +4 -4 +4 -4 +7 -7 -Space",
        "+Space 300 +4 -4 -Space",
        "+Space 300 +4 -4 +7 -7 -Space",
        "+Space 300 +4 -Space -4",
        "+Space 300 +4 +A -A -4 -Space",
    ] {
        for late in [false, true] {
            let mut b = Bench::new(SPACE);
            b.pc.num_lock_on();
            if late {
                // The loop does not run until all is over.
                for step in keys.split(' ').filter(|step| step.starts_with(['+', '-'])) {
                    let name = step[1..].replace('4', "Numpad4").replace('7', "Numpad7");
                    b.pc.key(place(&name), step.starts_with('+'));
                }
            } else {
                round(&mut b, keys);
            }
            b.pass(5_000_000);
            assert!(
                b.pc.held().is_empty(),
                "{keys}, late {late}: {:?}",
                b.pc.held()
            );
            assert!(b.board.held().is_empty(), "{keys}, late {late}");
            drop(b.pc.seen());
            round(&mut b, "+A -A");
            assert_eq!(b.pc.seen()[0].0.len(), 0, "{keys}, late {late}: a plain b");
        }
    }
}

/// The hand holds Shift, but for the programs it is X: they get digits and never
/// a Shift. In real Windows they were left with one.
#[test]
fn a_shift_that_is_another_key_does_not_reach_the_programs() {
    for keys in [
        "+LShift +4 -4 -LShift",
        "+LShift +4 +A -A -4 -LShift",
        "+LShift +4 -LShift -4",
    ] {
        let mut b = Bench::new("LShift = \"X\"\nA = \"B\"");
        b.pc.num_lock_on();
        round(&mut b, keys);
        let seen = b.pc.seen();
        let four = seen.iter().find(|seen| seen.1 == place("Numpad4"));
        let (shifts, _, vk) = four.unwrap_or_else(|| panic!("{keys}: {seen:?}"));
        assert!(shifts.is_empty() && *vk > 0x1000, "{keys}: a digit");
        assert!(!b.typed().contains("Shift"), "{keys}");
        assert!(
            b.pc.held().is_empty() && b.board.held().is_empty(),
            "{keys}"
        );
    }
}

/// Another program sends a number pad key; the Shift of the hand stays one.
#[test]
fn a_real_shift_counts_after_the_number_pad() {
    let mut b = Bench::new("A = \"B\"");
    b.pc.num_lock_on();
    round(&mut b, "+LShift +4 -4 -LShift");
    drop(b.pc.seen());
    b.key("LShift", true);
    round(&mut b, "+A -A -LShift");
    assert_eq!(b.pc.seen()[0].0, [place("LShift")]);
    assert!(b.pc.held().is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: ProptestConfig::default().cases.max(2_000),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn it_is_as_without_keyrx(steps in prop::collection::vec(0..4usize, 1..14), right in any::<bool>()) {
        // Which of two Shift keys Windows would lift is not known.
        let steps: Vec<usize> = steps.iter().map(|s| if right && *s == 0 { 4 } else { *s }).collect();
        let (b, seen) = with(&steps);
        prop_assert_eq!(seen, without(&steps));
        prop_assert!(b.pc.held().is_empty() && b.board.held().is_empty());
    }
}
