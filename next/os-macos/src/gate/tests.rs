use super::*;
use crate::events::What;

const ONE: Slot = Slot(1);
const TWO: Slot = Slot(2);

fn key(code: u16, down: bool, again: bool) -> Raw {
    Raw {
        sender: 0,
        what: What::Key { code, down, again },
        flags: 0,
        layout: 0,
        by_program: false,
    }
}

fn see(gate: &mut Gate, from: Slot, raw: Raw, at: Micros) -> Verdict {
    gate.see(from, Meaning::default(), &raw, at)
}

fn fetched(gate: &mut Gate) -> Vec<(u32, u16, bool)> {
    let strokes = gate.fetch().into_iter();
    strokes.map(|s| (s.from.0, s.place.0, s.down)).collect()
}

#[test]
fn a_taken_keyboard_is_stopped_and_another_passes() {
    let mut gate = Gate::default();
    gate.take(ONE, []);
    assert_eq!(see(&mut gate, ONE, key(0, true, false), 1), Verdict::Stop);
    assert_eq!(see(&mut gate, ONE, key(0, true, true), 2), Verdict::Stop);
    assert_eq!(see(&mut gate, TWO, key(0, true, false), 3), Verdict::Pass);
    assert_eq!(see(&mut gate, TWO, key(0, false, false), 4), Verdict::Pass);
    assert_eq!(see(&mut gate, ONE, key(0, false, false), 5), Verdict::Stop);
    assert_eq!(fetched(&mut gate), [(1, 0, true), (1, 0, false)]);
}

#[test]
fn a_release_goes_where_the_press_went() {
    let mut gate = Gate::default();
    gate.take(ONE, [Place(5)]);
    assert_eq!(see(&mut gate, ONE, key(5, true, true), 1), Verdict::Pass);
    assert_eq!(see(&mut gate, ONE, key(5, false, false), 1), Verdict::Pass);
    assert_eq!(see(&mut gate, ONE, key(5, true, false), 1), Verdict::Stop);
    gate.let_go(ONE);
    assert!(!gate.is_idle(), "the release of that key is ours");
    assert_eq!(see(&mut gate, ONE, key(5, false, false), 1), Verdict::Stop);
    assert!(gate.is_idle());
}

#[test]
fn events_of_programs_pass_and_are_not_remembered() {
    let mut gate = Gate::default();
    gate.take(ONE, []);
    let made = Raw {
        by_program: true,
        ..key(0, true, false)
    };
    assert_eq!(see(&mut gate, ONE, made, 1), Verdict::Pass);
    assert!(!gate.has_strokes());
}

#[test]
fn a_loop_that_hangs_loses_the_keyboard() {
    let mut gate = Gate::default();
    gate.take(ONE, []);
    let late = 10 + LOOP_IS_LATE + 1;
    assert_eq!(see(&mut gate, ONE, key(0, true, false), 10), Verdict::Stop);
    assert_eq!(
        see(&mut gate, ONE, key(1, true, false), late),
        Verdict::Pass
    );
    assert!(gate.gave_up() && !gate.is_taken() && !gate.has_strokes());
}

#[test]
fn modifiers_that_pass_are_known() {
    let mut gate = Gate::default();
    gate.take(ONE, [Place(0x38)]);
    let raw = Raw {
        what: What::Modifier { code: 0x3F },
        flags: FN_IS_DOWN,
        ..key(0, true, false)
    };
    assert_eq!(see(&mut gate, ONE, raw, 1), Verdict::Pass);
    assert_eq!(gate.passing(), 0x2_0002 | FN_IS_DOWN);
}
