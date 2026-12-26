//! Keyboards come, go and get other numbers while any keys are held.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{place, Bench};
use keyrx_os_windows::drivers::Seen;
use keyrx_os_windows::marks::{Driver, Marked};
use proptest::prelude::*;

/// What can happen to three keyboards.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// Presses a key that is up, or releases one that is down.
    Key(usize, usize),
    /// Every key that is down on it repeats.
    Repeat(usize),
    /// Its driver begins to mark with this number, or stops.
    Mark(usize, u16),
    /// keyrx gets a list with the numbers of now, or an empty one.
    List(bool),
    /// The loop runs, some ms later.
    Turn(u64),
}

const STEP_KEYS: [&str; 5] = ["CapsLock", "A", "Space", "LShift", "B"];

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        6 => (0..3usize, 0..STEP_KEYS.len()).prop_map(|(on, key)| Step::Key(on, key)),
        2 => (0..3usize).prop_map(Step::Repeat),
        // 0 is no mark; two can have the same.
        1 => (0..3usize, 0..8u16).prop_map(|(on, number)| Step::Mark(on, number)),
        2 => prop::bool::weighted(0.8).prop_map(Step::List),
        4 => (0..400u64).prop_map(Step::Turn),
    ]
}

/// Hands on three keyboards, and what the driver writes for each.
struct Hands {
    down: Vec<(usize, usize)>,
    marks: [u16; 3],
    /// Every number that a keyboard had.
    used: Vec<u16>,
}

impl Hands {
    fn key(&mut self, b: &mut Bench, on: usize, key: usize) {
        let was_down = self.down.contains(&(on, key));
        self.down.retain(|one| *one != (on, key));
        if !was_down {
            self.down.push((on, key));
        }
        let extra = usize::from(self.marks[on]) << 16;
        b.pc.key_from(extra, place(STEP_KEYS[key]), !was_down);
    }

    fn does(&mut self, b: &mut Bench, step: Step) {
        match step {
            Step::Key(on, key) => self.key(b, on, key),
            Step::Repeat(on) => {
                for (_, key) in self.down.iter().filter(|(who, _)| *who == on) {
                    let extra = usize::from(self.marks[on]) << 16;
                    b.pc.key_from(extra, place(STEP_KEYS[*key]), true);
                }
            }
            Step::Mark(on, number) => self.mark(on, number),
            Step::List(there) => b.pc.front.drivers_say(self.list(there)),
            Step::Turn(ms) => b.pass(ms * 1_000),
        }
    }

    /// While a key is held, a keyboard does not take over the number of another
    /// one: that would look the same as two keyboards with this key down.
    fn mark(&mut self, on: usize, number: u16) {
        let holds = self.down.iter().any(|(who, _)| *who == on);
        if holds && self.used.contains(&number) {
            return;
        }
        self.marks[on] = number;
        if number != 0 {
            self.used.push(number);
        }
    }

    fn list(&self, there: bool) -> Seen {
        let marked = (0..3).filter(|on| there && self.marks[*on] != 0);
        let marked = marked.map(|on| Marked {
            by: Driver::KbdAddId,
            number: self.marks[on],
            names: vec![format!("Keyboard {on}")],
        });
        Seen {
            marked: marked.collect(),
            driver: there,
            ..Seen::default()
        }
    }
}

const STEP_RULES: &str = "version = 1\n[[keyboard]]\nmatch = \"Keyboard 0\"\n[keyboard.keys]\n\
    CapsLock = \"LAlt\"\nA = \"LCtrl\"\n[[keyboard]]\nmatch = \"Keyboard 1\"\n[keyboard.keys]\n\
    B = \"LMeta\"\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nCapsLock = \"LCtrl\"\n\
    Space = { tap = \"Space\", hold = \"LShift\", after = 200 }\n";

proptest! {
    #![proptest_config(ProptestConfig {
        // PROPTEST_CASES=1000000 for a long search.
        cases: ProptestConfig::default().cases.max(20_000),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// No hand on any key, so nothing is down: whatever came, went or got
    /// another number meanwhile. With rules for all, and for single ones only.
    #[test]
    fn nothing_stays_down_when_no_key_is_held(
        steps in prop::collection::vec(step(), 1..60),
        for_all in any::<bool>(),
        japanese in any::<bool>(),
    ) {
        let single = STEP_RULES.split("[[keyboard]]\nmatch = \"*\"").next().unwrap();
        let mut b = Bench::with(if for_all { STEP_RULES } else { single }, Seen::default());
        let mut hands = Hands { down: Vec::new(), marks: [0; 3], used: Vec::new() };
        if japanese {
            b.pc.japanese();
        }
        for step in steps {
            hands.does(&mut b, step);
        }
        while let Some(&(on, key)) = hands.down.first() {
            hands.key(&mut b, on, key);
        }
        // Each repeat is a round of the loop of its own.
        (0..50).for_each(|_| b.pass(100_000));
        let mut held = b.pc.held();
        // The layout loses the release of a CapsLock beside Ctrl without keyrx,
        // too. No program holds that key for anything.
        held.retain(|key| !japanese || *key != place("CapsLock"));
        prop_assert!(held.is_empty(), "Windows holds {held:?}");
        prop_assert!(b.board.held().is_empty(), "keyrx holds {:?}", b.board.held());
    }
}
