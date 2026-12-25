//! The emergency keys, whatever the profile says.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{key, profile, Bench};
use keyrx_host::orders::Order;
use keyrx_host::os::{Signal, State};
use keyrx_host::protocol::Mode;

/// Takes the emergency keys away, as far as a configuration can.
const HOSTILE: &str = "Escape = \"A\"\nLCtrl = \"B\"\nRCtrl = \"C\"";

fn ab() -> Bench {
    Bench::new(Some(profile("ab", r#"A = "B""#)))
}

#[test]
fn emergency_keys_beat_a_hostile_profile() {
    let mut b = Bench::new(Some(profile("hostile", HOSTILE)));
    let k = b.plug("kbd");
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(k, name, true);
    }
    assert!(!b.computer.is_taken(k));
    assert_eq!(b.typed(), "+B +C -C -B", "and nothing stays down");
    assert_eq!(b.status().mode, Mode::Emergency);
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(k, name, false);
    }
    b.typed();
    b.key(k, "Escape", true);
    assert_eq!(b.typed(), "+Escape");
    b.key(k, "Escape", false);
    b.give(Order::Resume);
    assert!(b.computer.is_taken(k));
}

#[test]
fn escape_held_alone_works_too() {
    let mut b = Bench::new(Some(profile("hostile", HOSTILE)));
    let k = b.plug("kbd");
    b.key(k, "Escape", true);
    b.pass(4_999_000);
    assert!(b.computer.is_taken(k), "games ask for up to three seconds");
    b.pass(1_000);
    assert!(!b.computer.is_taken(k));
    assert_eq!(b.typed(), "+A -A");
    let notes = b.status().notes;
    assert!(notes[0].contains("emergency"), "{notes:?}");
    b.give(Order::Resume);
    assert_eq!(b.status().notes, Vec::<String>::new());
}

/// The computer is so busy that the release is there before the service runs.
#[test]
fn escape_counts_by_how_long_it_was_held_not_by_when_it_is_read() {
    for (held, expected) in [(4_999, Mode::Remapping), (5_001, Mode::Emergency)] {
        let mut b = ab();
        let k = b.plug("kbd");
        b.key(k, "Escape", true);
        b.computer.pass(held * 1000);
        b.computer.key(k, key("Escape"), false);
        b.computer.pass(700_000);
        b.turn();
        assert_eq!(b.status().mode, expected, "{held} ms");
        assert_eq!(b.typed(), "+Escape -Escape", "{held} ms");
    }
}

/// Something lies on another keyboard, on a key that has no name in keyrx.
#[test]
fn escape_works_while_a_nameless_key_repeats() {
    let mut b = ab();
    let (k, other) = (b.plug("kbd"), b.plug("two"));
    let say = |b: &mut Bench, state| {
        b.computer
            .other(other, Signal::Unnamed { code: 700, state });
        b.turn();
    };
    say(&mut b, State::Down);
    b.key(k, "Escape", true);
    for _ in 0..49 {
        b.pass(100_000);
        say(&mut b, State::Repeat);
    }
    say(&mut b, State::Up);
    assert_eq!(b.status().mode, Mode::Remapping);
    b.pass(100_000);
    assert_eq!(b.status().mode, Mode::Emergency);
    b.key(k, "Escape", false);
    // Pressing one is typing, as with any other key.
    b.give(Order::Resume);
    b.key(k, "Escape", true);
    say(&mut b, State::Down);
    b.pass(6_000_000);
    assert_eq!(b.status().mode, Mode::Remapping);
}

#[test]
fn escape_works_with_a_stuck_key_but_not_while_typing() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "C", true);
    b.key(k, "Escape", true);
    b.pass(5_000_000);
    assert_eq!(b.status().mode, Mode::Emergency);
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "Escape", true);
    b.pass(4_000_000);
    b.key(k, "C", true);
    b.key(k, "C", false);
    b.pass(10_000_000);
    assert_eq!(b.status().mode, Mode::Remapping);
}
