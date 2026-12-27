#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::made_up::R_ALT;
use super::*;
use proptest::prelude::*;

const ONE: Slot = Slot(0);
const TWO: Slot = Slot(1);
const A: (u32, u32) = (0x1E, 0x41);
const B: (u32, u32) = (0x30, 0x42);

fn raw((scan, vk): (u32, u32), down: bool) -> Raw {
    Raw {
        scan,
        vk,
        down,
        ..Raw::default()
    }
}

fn kinds(gate: &mut Gate) -> Vec<(u16, Kind)> {
    let mut all = Vec::new();
    while gate.has_strokes() {
        all.extend(gate.fetch().iter().map(|s| (s.place.0, s.kind)));
    }
    all
}

fn taken() -> Gate {
    let mut gate = Gate::default();
    gate.take(ONE, [], (0, 0));
    gate
}

#[test]
fn keys_pass_until_it_is_taken_and_then_go_to_the_loop() {
    let mut gate = Gate::default();
    assert_eq!(gate.see(ONE, &raw(A, true), 1), Verdict::Pass);
    gate.take(ONE, [Place(0x2A)], (1, 0));
    assert_eq!(gate.see(ONE, &raw(B, true), 2), Verdict::Stop);
    assert_eq!(gate.see(ONE, &raw(A, true), 2), Verdict::Pass, "it repeats");
    let shift = raw((0x2A, 0xA0), true);
    assert_eq!(
        gate.see(ONE, &shift, 2),
        Verdict::Pass,
        "held before the hook"
    );
    assert_eq!(
        gate.see(ONE, &raw(A, false), 3),
        Verdict::Pass,
        "pressed before"
    );
    assert_eq!(gate.see(ONE, &raw(B, false), 4), Verdict::Stop);
    assert_eq!(kinds(&mut gate), [(0x30, Kind::Down), (0x30, Kind::Up)]);
}

#[test]
fn a_key_held_while_it_is_let_go_stays_silent_until_its_release() {
    let mut gate = taken();
    gate.see(ONE, &raw(A, true), 1);
    drop(gate.let_go(ONE));
    assert_eq!(gate.closes(&[]), None);
    assert!(!gate.is_idle());
    assert_eq!(
        gate.see(ONE, &raw(A, true), 500_000),
        Verdict::Stop,
        "repeat"
    );
    assert_eq!(gate.see(ONE, &raw(B, true), 510_000), Verdict::Pass);
    assert_eq!(gate.see(ONE, &raw(A, false), 520_000), Verdict::Stop);
    assert!(gate.is_idle());
    assert_eq!(gate.see(ONE, &raw(A, true), 530_000), Verdict::Pass);
    assert!(!gate.has_strokes());
}

#[test]
fn injected_keys_pass_and_are_not_even_noticed() {
    let mut gate = taken();
    let mut sent = raw(A, true);
    sent.injected = true;
    assert_eq!(gate.see(ONE, &sent, 1), Verdict::Pass);
    sent.scan = 0x21D;
    assert_eq!(gate.see(ONE, &sent, 1), Verdict::Pass);
    assert!(!gate.has_strokes());
    gate.see(ONE, &raw(A, true), 2);
    sent = raw(A, false);
    sent.injected = true;
    assert_eq!(gate.see(ONE, &sent, 3), Verdict::Pass);
    assert_eq!(kinds(&mut gate), [(0x1E, Kind::Down)], "a real one is down");
}

#[test]
fn a_repeat_comes_alone_and_a_missed_release_is_made_up_for() {
    let mut gate = taken();
    gate.see(ONE, &raw(A, true), 0);
    gate.see(ONE, &raw(B, true), 10);
    gate.see(ONE, &raw(B, true), 900_000);
    gate.see(ONE, &raw(B, false), 900_010);
    let fetched: Vec<usize> = (0..3).map(|_| gate.fetch().len()).collect();
    assert_eq!(fetched, [2, 1, 1]);
    gate.see(ONE, &raw(A, true), 4_000_000);
    let expected = [(0x1E, Kind::Up), (0x1E, Kind::Down)];
    assert_eq!(kinds(&mut gate), expected);
}

#[test]
fn the_ctrl_of_altgr_is_stopped_unless_we_send_altgr() {
    let mut gate = taken();
    let ctrl = raw((0x21D, 0xA2), true);
    assert_eq!(gate.see(ONE, &ctrl, 1), Verdict::Stop);
    assert!(!gate.has_strokes(), "it is no key");
    gate.sends_alt = true;
    assert_eq!(gate.see(ONE, &ctrl, 2), Verdict::Pass);
    gate.sends_alt = false;
    drop(gate.let_go(ONE));
    assert_eq!(gate.closes(&[]), None);
    assert_eq!(gate.see(ONE, &ctrl, 3), Verdict::Pass);
}

#[test]
fn a_japanese_key_without_release_is_a_tap() {
    let mut gate = taken();
    let caps = (0x3A, 0xF0);
    for at in [0, 500_000, 533_000, 566_000] {
        assert_eq!(gate.see(ONE, &raw(caps, true), at), Verdict::Stop);
    }
    let tap = [(0x3A, Kind::Down), (0x3A, Kind::Up)];
    assert_eq!(kinds(&mut gate), [tap, tap].concat());
    assert!(gate.down.is_empty(), "nothing can stay down");
}

#[test]
fn a_loop_that_hangs_loses_the_keyboard() {
    let mut gate = taken();
    assert_eq!(gate.see(ONE, &raw(A, true), 0), Verdict::Stop);
    assert_eq!(gate.see(ONE, &raw(A, false), 999_999), Verdict::Stop);
    assert_eq!(gate.see(ONE, &raw(B, true), 1_000_001), Verdict::Pass);
    assert!(gate.gave_up() && !gate.is_taken() && !gate.has_strokes());
    gate.take(ONE, [], (0, 0));
    assert!(!gate.gave_up());
}

#[test]
fn after_out_of_sight_nothing_is_known() {
    let mut gate = taken();
    gate.see(ONE, &raw(A, true), 0);
    gate.forget();
    assert!(gate.is_idle() && !gate.has_strokes());
    assert_eq!(gate.see(ONE, &raw(A, true), 10), Verdict::Pass);
}

#[test]
fn each_keyboard_is_taken_for_itself() {
    let mut gate = taken();
    assert_eq!(gate.see(TWO, &raw(A, true), 1), Verdict::Pass);
    assert_eq!(gate.see(ONE, &raw(A, true), 2), Verdict::Stop);
    assert_eq!(gate.see(ONE, &raw(A, false), 3), Verdict::Stop);
    assert_eq!(gate.see(TWO, &raw(A, false), 4), Verdict::Pass);
    gate.see(ONE, &raw(B, true), 5);
    gate.take(TWO, [], (6, 0));
    gate.see(TWO, &raw(A, true), 7);
    let from: Vec<_> = gate.queue.iter().map(|s| s.from).collect();
    assert_eq!(from, [ONE, ONE, ONE, TWO]);
    gate.list_changed(&[TWO], Slot(9));
    assert!(gate.queue.iter().all(|s| s.from == ONE) && gate.is_taken());
    // B is still down on the first one.
    assert_eq!(gate.see(ONE, &raw(B, true), 8), Verdict::Stop);
    drop(gate.let_go(ONE));
    assert_eq!(gate.closes(&[]), None);
    assert!(!gate.is_idle(), "until B is released");
    gate.see(ONE, &raw(B, false), 9);
    assert!(gate.is_idle());
}

/// The same key may repeat before its release, now from another number.
#[test]
fn a_held_key_that_gets_another_keyboard_goes_on_where_it_was() {
    const REST: Slot = Slot(9);
    let mut gate = taken();
    gate.list_changed(&[], REST);
    gate.see(ONE, &raw(A, true), 1);
    gate.list_changed(&[], REST);
    gate.take(TWO, [], (2, 0));
    assert_eq!(gate.see(TWO, &raw(A, true), 3), Verdict::Stop);
    assert_eq!(gate.see(TWO, &raw(A, false), 4), Verdict::Stop);
    let all: Vec<_> = gate.queue.iter().map(|s| (s.from, s.kind)).collect();
    assert_eq!(
        all,
        [(ONE, Kind::Down), (ONE, Kind::Again), (ONE, Kind::Up)]
    );

    // The other programs saw this press, so they get its repeat and its end.
    let mut gate = Gate::default();
    assert_eq!(gate.see(ONE, &raw(A, true), 1), Verdict::Pass);
    gate.list_changed(&[ONE], REST);
    gate.take(TWO, [], (2, 0));
    assert_eq!(gate.see(TWO, &raw(A, true), 3), Verdict::Pass);
    // Long after, too.
    assert_eq!(gate.see(TWO, &raw(A, true), 9_000_000), Verdict::Pass);
    assert_eq!(gate.see(TWO, &raw(A, false), 9_000_001), Verdict::Pass);
    assert!(!gate.has_strokes());
}

#[test]
fn a_release_of_nobody_ends_every_press_of_that_key() {
    let mut gate = taken();
    gate.take(TWO, [], (0, 0));
    gate.list_changed(&[], Slot(9));
    gate.see(ONE, &raw(A, true), 1);
    gate.see(TWO, &raw(A, true), 2);
    // The driver of the second stops marking.
    assert_eq!(gate.see(Slot(9), &raw(A, false), 3), Verdict::Stop);
    let ups = gate.queue.iter().filter(|s| s.kind == Kind::Up);
    let ups: Vec<_> = ups.map(|s| s.from).collect();
    assert_eq!(ups, [ONE, TWO]);
    assert!(gate.down.is_empty());
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Key(usize, bool),
    Take,
    LetGo,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        8 => (0..4usize, any::<bool>()).prop_map(|(k, d)| Step::Key(k, d)),
        1 => Just(Step::Take),
        1 => Just(Step::LetGo),
    ]
}

proptest! {
    /// Whatever happens, both sides see whole strokes: a release goes where
    /// its press went.
    #[test]
    fn nobody_gets_half_a_stroke(steps in prop::collection::vec(step(), 1..200)) {
        let mut gate = Gate::default();
        let mut went: [Option<Verdict>; 4] = [None; 4];
        for (at, step) in steps.iter().enumerate() {
            match *step {
                Step::Take => gate.take(ONE, [], (at as Micros, 0)),
                Step::LetGo => drop(gate.let_go(ONE)),
                Step::Key(key, down) => {
                    // A person can only release what is down.
                    if !down && went[key].is_none() {
                        continue;
                    }
                    let scan = [0x1E, 0x30, 0x1D, 0x38][key];
                    let now = gate.see(ONE, &raw((scan, 1), down), at as Micros);
                    gate.fetch();
                    if !down {
                        prop_assert_eq!(went[key].take(), Some(now));
                    } else {
                        let first = *went[key].get_or_insert(now);
                        prop_assert_eq!(now, first, "a repeat");
                    }
                }
            }
        }
    }
}

/// `AltGr` went down where the gate did not see it, and the programs perhaps did.
#[test]
fn a_ctrl_of_altgr_that_nobody_saw_go_down_may_go_up() {
    let mut gate = taken();
    assert_eq!(gate.see(ONE, &raw((0x21D, 0xA2), false), 1), Verdict::Pass);
    gate.take(ONE, [R_ALT], (2, 0));
    for down in [true, false] {
        let ctrl = gate.see(ONE, &raw((0x21D, 0xA2), down), 3);
        assert_eq!(ctrl, Verdict::Pass, "the programs hold AltGr");
    }
}

/// The hand presses 8 again while the loop still sends its first release, which
/// Windows made anew: it is not the end of the second press.
#[test]
fn a_release_that_the_loop_sends_is_not_one_of_the_hand() {
    const EIGHT: (u32, u32) = (0x48, 0x26);
    let mut gate = taken();
    gate.see(ONE, &raw(EIGHT, true), 1);
    gate.sends_up.push(Place(0x48));
    assert_eq!(gate.see(ONE, &raw(EIGHT, false), 2), Verdict::Pass, "ours");
    assert_eq!(
        gate.see(ONE, &raw(EIGHT, false), 3),
        Verdict::Stop,
        "the hand"
    );
    assert_eq!(kinds(&mut gate), [(0x48, Kind::Down), (0x48, Kind::Up)]);
}
