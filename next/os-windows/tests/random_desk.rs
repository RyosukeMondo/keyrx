//! One keyboard without a driver, and everything that disturbs it: real Ctrl,
//! Alt and `AltGr`, `NumLock`, the lock screen, windows of an administrator,
//! pause, another layout, other programs that send keys.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{place, Bench};
use keyrx_host::orders::Order;
use proptest::prelude::*;

#[derive(Clone, Copy, Debug)]
enum Step {
    /// Presses a key that is up, or releases one that is down.
    Key(usize),
    /// The key pressed last repeats.
    Repeat,
    /// The same two, but while keyrx sends something.
    KeyMeanwhile(usize),
    RepeatMeanwhile,
    /// The loop runs, some ms later.
    Turn(u64),
    Lock(bool),
    Administrator(bool),
    Pause(bool),
    Layout(bool),
    /// Another program sends `CapsLock`.
    Foreign(bool),
    /// The hook of another program is slow, or not any more.
    Slow(bool),
    /// The same, and keyrx does not know how long Windows waits.
    Impatient(bool),
    /// Raw Input is so many keys behind.
    TellsAfter(usize),
}

const CAPS: usize = 0;
const KEYS: [&str; 12] = [
    "CapsLock", "A", "Space", "LShift", "LCtrl", "RCtrl", "LAlt", "RAlt", "RShift", "Numpad4",
    "Numpad8", "C",
];
/// Shift itself has a rule, and a key of the number pad gives it.
const SHIFT_RULES: &str = "LShift = \"Numpad4\"\nRShift = \"F\"\nNumpad8 = \"LShift\"\nA = \"B\"";
const RULES: &str = "CapsLock = \"LCtrl\"\nA = \"B\"\n\
    Space = { tap = \"Space\", hold = \"LShift\", after = 200 }";

/// What may happen beside typing.
#[derive(Clone, Copy, Default, Debug)]
struct Allowed {
    out_of_sight: bool,
    pause: bool,
    layout: bool,
    foreign: bool,
    num_lock: bool,
    slow: bool,
    /// Not with `NumLock`: nobody tells that a Shift which Windows makes up went past.
    impatient: bool,
    /// The loop runs after every step.
    prompt: bool,
    /// [`SHIFT_RULES`].
    shift_has_a_rule: bool,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => Just(Step::Key(CAPS)),
        3 => Just(Step::Key(2)),
        3 => (9..11usize).prop_map(Step::Key),
        7 => (1..KEYS.len()).prop_map(Step::Key),
        3 => Just(Step::Repeat),
        3 => (0..KEYS.len()).prop_map(Step::KeyMeanwhile),
        2 => Just(Step::RepeatMeanwhile),
        5 => (0..400u64).prop_map(Step::Turn),
        1 => any::<bool>().prop_map(Step::Lock),
        1 => any::<bool>().prop_map(Step::Administrator),
        1 => any::<bool>().prop_map(Step::Pause),
        1 => any::<bool>().prop_map(Step::Layout),
        1 => any::<bool>().prop_map(Step::Foreign),
        1 => any::<bool>().prop_map(Step::Slow),
        1 => any::<bool>().prop_map(Step::Impatient),
        1 => (0..4usize).prop_map(Step::TellsAfter),
    ]
}

struct Desk {
    b: Bench,
    allowed: Allowed,
    down: Vec<usize>,
    last: Option<usize>,
    foreign: bool,
}

impl Desk {
    fn new(allowed: Allowed, japanese: bool, chance: u64) -> Self {
        let b = Bench::new(if allowed.shift_has_a_rule {
            SHIFT_RULES
        } else {
            RULES
        });
        b.pc.layout(japanese);
        if allowed.num_lock {
            b.pc.num_lock_on();
        }
        if chance != 0 {
            b.pc.fickle(chance);
        }
        let (down, last, foreign) = (Vec::new(), None, false);
        Self {
            b,
            allowed,
            down,
            last,
            foreign,
        }
    }

    fn key(&mut self, key: usize) {
        let down = self.moves(key);
        while self.b.pc.hand_moves() {}
        self.b.pc.key(place(KEYS[key]), down);
    }

    /// Whether the key goes down.
    fn moves(&mut self, key: usize) -> bool {
        let was_down = self.down.contains(&key);
        self.down.retain(|one| *one != key);
        if was_down {
            self.last = self.last.filter(|last| *last != key);
        } else {
            self.down.push(key);
            self.last = Some(key);
        }
        !was_down
    }

    fn foreign(&mut self, down: bool) {
        self.foreign = down;
        self.b.pc.foreign(place("CapsLock"), down);
    }

    fn does(&mut self, step: Step) {
        let (b, may) = (&mut self.b, self.allowed);
        match step {
            Step::Key(key) => self.key(key),
            Step::Repeat => {
                while b.pc.hand_moves() {}
                if let Some(last) = self.last {
                    b.pc.key(place(KEYS[last]), true);
                }
            }
            Step::KeyMeanwhile(key) => {
                let down = self.moves(key);
                self.b.pc.key_meanwhile(place(KEYS[key]), down);
            }
            Step::RepeatMeanwhile => {
                if let Some(last) = self.last {
                    b.pc.key_meanwhile(place(KEYS[last]), true);
                }
            }
            Step::Turn(ms) => b.pass(ms * 1_000),
            Step::Lock(on) if may.out_of_sight => {
                b.pc.elevated(false);
                b.pc.lock(on);
                b.turn();
            }
            Step::Administrator(on) if may.out_of_sight => {
                b.pc.lock(false);
                b.pc.elevated(on);
                b.turn();
            }
            Step::Pause(on) if may.pause => b.order(if on { Order::Pause } else { Order::Resume }),
            Step::Layout(japanese) if may.layout => b.pc.layout(japanese),
            Step::Foreign(down) if may.foreign => self.foreign(down),
            Step::Slow(on) if may.slow => b.pc.slow(on),
            Step::Impatient(on) if may.impatient => b.pc.impatient(on),
            Step::TellsAfter(keys) => b.pc.tells_after(keys),
            _ => {}
        }
        if may.prompt {
            (0..4).for_each(|_| self.b.turn());
        }
    }

    /// The ordinary desktop, the rules in use, no hand on any key.
    fn all_is_over(&mut self) {
        self.b.pc.slow(false);
        self.b.pc.impatient(false);
        self.b.pc.lock(false);
        self.b.pc.elevated(false);
        self.b.turn();
        self.b.order(Order::Resume);
        if self.foreign {
            self.foreign(false);
        }
        while let Some(&key) = self.down.last() {
            self.key(key);
            if self.allowed.prompt {
                self.b.turn();
            }
        }
        while self.b.pc.hand_moves() {}
        self.b.pc.tells_after(0);
        // Each repeat is a round of the loop of its own.
        (0..60).for_each(|_| self.b.pass(100_000));
    }

    /// The keys with the Shift that the programs see; `steps` like `+A -A`.
    fn types(&mut self, steps: &str) -> Vec<(usize, String)> {
        drop(self.b.pc.seen());
        for step in steps.split(' ') {
            self.b.key(&step[1..], step.starts_with('+'));
        }
        let name = |(shifts, key, _): (Vec<_>, keyrx_os_windows::keys::Place, u32)| {
            let name = key.key().and_then(keyrx_engine::Key::name).unwrap();
            (shifts.len(), name.to_owned())
        };
        self.b.pc.seen().into_iter().map(name).collect()
    }
}

/// `None` if all is well.
fn what_is_wrong(steps: &[Step], allowed: Allowed, japanese: bool, chance: u64) -> Option<String> {
    let mut desk = Desk::new(allowed, japanese, chance);
    for step in steps {
        desk.does(*step);
    }
    desk.all_is_over();
    let mut held = desk.b.pc.held();
    // The Japanese layout loses the release of a CapsLock beside Ctrl without
    // keyrx, too. No program holds that key for anything.
    let loses = japanese || allowed.layout;
    held.retain(|key| !loses || *key != place("CapsLock"));
    let board = desk.b.board.held();
    if !held.is_empty() || !board.is_empty() {
        let typed = desk.b.typed();
        return Some(format!("Windows holds {held:?}, keyrx {board:?}: {typed}"));
    }
    let plain = desk.types("+A -A");
    if plain != [(0, "B".to_owned())] {
        return Some(format!("A gives {plain:?}"));
    }
    let shifted = desk.types("+LShift +A -A -LShift +RShift +A -A -RShift");
    if !allowed.shift_has_a_rule && shifted != [(1, "B".to_owned()), (1, "B".to_owned())] {
        return Some(format!("Shift and A give {shifted:?}"));
    }
    let left = desk.b.pc.held();
    let left: Vec<_> = left.iter().filter(|p| **p != place("CapsLock")).collect();
    (!left.is_empty()).then(|| format!("after a stroke of Shift: {left:?}"))
}

/// No hand on any key: nothing of keyrx is down, A gives a plain b, and Shift works.
macro_rules! nothing_stays {
    ($($name:ident: $allowed:expr;)*) => { proptest! {
        #![proptest_config(ProptestConfig {
            // PROPTEST_CASES=1000000 for a long search.
            cases: ProptestConfig::default().cases.max(40_000),
            failure_persistence: None,
            max_shrink_iters: 20_000,
            ..ProptestConfig::default()
        })]
        $(#[test]
        fn $name(
            steps in prop::collection::vec(step(), 1..50),
            japanese in any::<bool>(),
            prompt in any::<bool>(),
            chance in prop_oneof![Just(0), any::<u64>()],
        ) {
            let allowed = Allowed { prompt, ..$allowed };
            let wrong = what_is_wrong(&steps, allowed, japanese, chance);
            prop_assert!(wrong.is_none(), "{}", wrong.unwrap());
        })*
    } };
}

const NOTHING: Allowed = Allowed {
    out_of_sight: false,
    pause: false,
    layout: false,
    foreign: false,
    num_lock: false,
    slow: false,
    impatient: false,
    prompt: false,
    shift_has_a_rule: false,
};

nothing_stays! {
    typing: NOTHING;
    typing_with_num_lock: Allowed { num_lock: true, ..NOTHING };
    out_of_sight: Allowed { out_of_sight: true, ..NOTHING };
    out_of_sight_with_num_lock: Allowed { out_of_sight: true, num_lock: true, ..NOTHING };
    pause: Allowed { pause: true, num_lock: true, ..NOTHING };
    another_layout: Allowed { layout: true, ..NOTHING };
    other_programs: Allowed { foreign: true, ..NOTHING };
    a_slow_hook: Allowed { slow: true, impatient: true, pause: true, ..NOTHING };
    a_slow_hook_with_num_lock: Allowed { slow: true, num_lock: true, pause: true, ..NOTHING };
    rules_for_shift: Allowed { shift_has_a_rule: true, pause: true, num_lock: true, ..NOTHING };
    everything: Allowed {
        out_of_sight: true, pause: true, layout: true, foreign: true, num_lock: true, ..NOTHING
    };
}
