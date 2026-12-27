#![allow(clippy::unwrap_used)]
use super::*;

const PAD: Slot = Slot(1);
const DESK: Slot = Slot(2);
const HOUR: Micros = 3_600_000_000;

fn c(down: bool, time: u32) -> Raw {
    Raw {
        scan: 0x2E,
        vk: 0x43,
        down,
        time,
        ..Raw::default()
    }
}

/// The keys of the pad are taken.
fn taken() -> Gate {
    let mut gate = Gate::default();
    gate.take(PAD, [], (0, 0));
    gate.list_changed(&[], Slot(9));
    gate
}

fn kinds(gate: &mut Gate) -> Vec<Kind> {
    gate.fetch().iter().map(|stroke| stroke.kind).collect()
}

/// The hook and Raw Input both tell of the release on the desk, in any order.
#[test]
fn a_release_counts_once() {
    for hook_first in [true, false] {
        let mut gate = taken();
        gate.see(PAD, &c(true, 10), 1);
        gate.see(DESK, &c(true, 20), 2);
        gate.went_by(DESK, &c(true, 20), 2);
        if hook_first {
            gate.see(DESK, &c(false, 30), 3);
        }
        gate.went_by(DESK, &c(false, 30), 3);
        if !hook_first {
            gate.see(DESK, &c(false, 30), 3);
        }
        assert_eq!(kinds(&mut gate), [Kind::Down], "{hook_first}");
        gate.see(PAD, &c(false, 40), 4);
        assert_eq!(kinds(&mut gate), [Kind::Up], "{hook_first}");
    }
}

/// Two keyboards can move a key in the same tick of the clock.
#[test]
fn what_went_past_on_one_keyboard_is_not_said_of_another() {
    let mut gate = taken();
    gate.went_by(DESK, &c(true, 10), 1);
    assert_eq!(gate.see(PAD, &c(true, 10), 1), Verdict::Stop);
    gate.see(PAD, &c(false, 11), 1);
    drop(kinds(&mut gate));
    // What is told of one is not forgotten for the other either.
    gate.went_by(PAD, &c(true, 12), 1);
    gate.went_by(DESK, &c(true, 13), 1);
    assert_eq!(gate.see(PAD, &c(true, 12), 1), Verdict::Pass);
    gate.see(PAD, &c(false, 14), 1);
    gate.see(PAD, &c(true, 15), 1);
    let late = Raw {
        late: true,
        ..c(true, 20)
    };
    assert_eq!(gate.see(DESK, &late, 2), Verdict::Pass);
    assert_eq!(kinds(&mut gate), [Kind::Down], "the pad still holds it");
}

#[test]
fn a_press_that_is_told_before_the_hook_is_asked_passes() {
    let mut gate = taken();
    gate.went_by(PAD, &c(true, 10), 1);
    assert_eq!(gate.see(PAD, &c(true, 10), 1), Verdict::Pass);
    assert_eq!(gate.see(PAD, &c(false, 20), 2), Verdict::Pass);
    assert!(kinds(&mut gate).is_empty());
}

/// The hook hears of the press after the whole stroke was told.
#[test]
fn a_stroke_that_is_over_leaves_nothing_down() {
    let mut gate = taken();
    gate.went_by(PAD, &c(false, 20), 1);
    gate.see(PAD, &c(true, 10), 2);
    assert!(!gate.is_down(c(true, 0).place()));
    assert_eq!(kinds(&mut gate), [Kind::Down, Kind::Up]);
}

/// The clock of Windows went around, so the old release looks newer.
#[test]
fn an_old_release_ends_no_new_press() {
    let mut gate = taken();
    gate.went_by(PAD, &c(false, 1_000), 0);
    let later = 1_010 + (1 << 31);
    gate.see(PAD, &c(true, later), 596 * HOUR);
    assert_eq!(kinds(&mut gate), [Kind::Down]);
}
