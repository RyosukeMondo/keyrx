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

/// Whole strokes on the desk, of which the hook hears nothing, all, or late.
#[test]
fn strokes_that_go_past_on_the_desk_leave_the_pad_alone() {
    let (down, up) = (c(true, 20), c(false, 30));
    let (again, end) = (c(true, 40), c(false, 50));
    // `true`: the hook hears it; `false`: Raw Input tells it.
    let orders: [&[(bool, &Raw)]; 4] = [
        &[(false, &down), (false, &up)],
        &[(false, &down), (true, &up), (false, &up)],
        &[(false, &down), (false, &up), (true, &down), (true, &up)],
        &[
            (true, &down),
            (true, &up),
            (true, &again),
            (true, &end),
            (false, &down),
            (false, &up),
            (false, &again),
            (false, &end),
        ],
    ];
    for order in orders {
        let mut gate = taken();
        gate.see(PAD, &c(true, 10), 1);
        for (hook, raw) in order {
            if *hook {
                gate.see(DESK, raw, 2);
            } else {
                gate.went_by(DESK, raw, 2);
            }
        }
        assert_eq!(kinds(&mut gate), [Kind::Down], "{order:?}");
        gate.see(PAD, &c(false, 60), 3);
        assert_eq!(kinds(&mut gate), [Kind::Up], "{order:?}");
    }
}

/// Without a mark nobody knows which keyboard it is, so a release whose press was
/// not told ends the press of any keyboard: better too early than never.
#[test]
fn a_release_without_a_press_of_its_own_ends_any_press() {
    let rest = Slot(9);
    // Its last stroke is over, or its press was told under another list.
    for is_over in [true, false] {
        let mut gate = taken();
        gate.went_by(rest, &c(true, 5), 1);
        if is_over {
            gate.went_by(rest, &c(false, 6), 1);
        } else {
            gate.list_changed(&[], rest);
        }
        gate.see(PAD, &c(true, 10), 2);
        gate.went_by(rest, &c(false, 30), 3);
        assert_eq!(kinds(&mut gate), [Kind::Down, Kind::Up], "{is_over}");
    }
}

/// Two strokes go past. The hook does not hear the first release, and Raw Input
/// tells it after the second press, which goes on.
#[test]
fn the_release_of_the_stroke_before_does_not_end_a_press_that_went_past() {
    let mut gate = taken();
    let late = |raw| Raw { late: true, ..raw };
    gate.see(PAD, &late(c(true, 10)), 1);
    gate.see(PAD, &late(c(true, 30)), 3);
    gate.went_by(PAD, &c(true, 10), 3);
    gate.went_by(PAD, &c(false, 20), 3);
    assert_eq!(gate.see(PAD, &c(true, 40), 4), Verdict::Pass, "it repeats");
    assert_eq!(gate.see(PAD, &c(false, 50), 5), Verdict::Pass);
    assert!(!gate.is_down(c(true, 0).place()));
    assert!(kinds(&mut gate).is_empty());
}

/// The same key on two keyboards, all told late. The second press is not one of the
/// first keyboard, so the release of that one still ends its own.
#[test]
fn a_press_that_went_past_on_one_keyboard_does_not_renew_that_of_another() {
    let rest = Slot(9);
    let mut gate = taken();
    gate.list_changed(&[], rest);
    gate.take(PAD, [], (0, 0));
    gate.take(rest, [], (0, 0));
    let late = |raw| Raw { late: true, ..raw };
    gate.see(PAD, &late(c(true, 10)), 1);
    gate.see(rest, &late(c(true, 30)), 3);
    for (from, raw) in [
        (PAD, c(true, 10)),
        (PAD, c(false, 20)),
        (rest, c(true, 30)),
        (rest, c(false, 40)),
    ] {
        gate.went_by(from, &raw, 5);
    }
    assert_eq!(gate.see(PAD, &c(true, 60_000), 60_000_000), Verdict::Stop);
}
