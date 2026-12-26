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
    pc.num_lock();
    hands(steps, &mut |name, down| pc.key(place(name), down));
    pc.seen()
}

fn with(steps: &[usize]) -> (Bench, Vec<Seen>) {
    let mut b = Bench::new("F1 = \"F2\"");
    b.pc.num_lock();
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
    b.pc.num_lock();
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
