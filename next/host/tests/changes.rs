//! Another configuration in the middle of typing: nothing sticks, nothing is
//! typed twice, and what is typed afterwards is what a fresh start would type.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::{key, profile, Bench};
use keyrx_engine::Key;
use keyrx_host::orders::{Order, Profile};
use proptest::prelude::*;

const KEYS: [&str; 10] = [
    "A", "S", "J", "K", "H", "Space", "RShift", "CapsLock", "F1", "LCtrl",
];

/// Each has tap-hold, chord, one-shot, and layer keys, on other keys.
fn profiles() -> [Profile; 2] {
    let nav = "[[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\n";
    let one = format!(
        r#"A = {{ tap = "A", hold = "LShift", typing = "other_hand", after = 150 }}
Space = {{ tap = "Space", hold_layer = "nav" }}
"J+K" = {{ layer = "nav" }}
"J+K+H" = "LCtrl+C"
RShift = {{ once = "RShift", within = 900 }}
CapsLock = {{ toggle = "nav" }}
F1 = "LCtrl+C"
{nav}H = "Left"
S = {{ type = ["X", "Y"] }}
"#
    );
    let two = format!(
        r#"J = {{ tap = "J", hold = "RCtrl", pause = 100 }}
CapsLock = {{ layer = "nav" }}
"A+S" = "LAlt+Tab"
A = {{ once = "LMeta" }}
Space = "LShift"
F1 = {{ tap = "F1", hold = "LCtrl" }}
{nav}H = "Home"
K = {{ hold_layer = "nav" }}
"#
    );
    [profile("one", &one), profile("two", &two)]
}

/// `(keyboard, key, time after it)`: the key goes down, or up if it is down.
type Typing = Vec<(usize, usize, u64)>;

fn typing() -> impl Strategy<Value = Typing> {
    let time = prop_oneof![1 => Just(0), 4 => 0..90_000u64, 1 => 0..400_000u64];
    let board = prop_oneof![4 => Just(0usize), 1 => Just(1)];
    prop::collection::vec((board, 0..KEYS.len(), time), 0..30)
}

struct Hands {
    bench: Bench,
    boards: [keyrx_host::os::KeyboardId; 2],
    down: Vec<(usize, usize)>,
}

impl Hands {
    fn new(profile: Profile) -> Self {
        let mut bench = Bench::new(Some(profile));
        let boards = ["kbd", "two"].map(|name| bench.plug(name));
        Self {
            bench,
            boards,
            down: Vec::new(),
        }
    }

    /// Types, without the releases of `not` that come before a new press.
    fn types(&mut self, typing: &Typing, mut not: Vec<(usize, usize)>) {
        for &(board, key, time) in typing {
            let this = (board, key);
            if let Some(at) = not.iter().position(|k| *k == this) {
                not.remove(at);
            } else {
                self.toggle(this);
            }
            self.bench.pass(time);
        }
    }

    fn toggle(&mut self, this: (usize, usize)) {
        let at = self.down.iter().position(|k| *k == this);
        match at {
            Some(at) => drop(self.down.remove(at)),
            None => self.down.push(this),
        }
        let (board, name) = (self.boards[this.0], KEYS[this.1]);
        self.bench.computer.key(board, key(name), at.is_none());
        self.bench.turn();
    }

    fn sent(&self) -> Vec<(Key, bool)> {
        self.bench.computer.typed_keys()
    }
}

/// What is down after `sent`; no key goes down twice.
fn left(sent: &[(Key, bool)]) -> Vec<Key> {
    let mut down = Vec::new();
    for &(key, press) in sent {
        let at = down.iter().position(|k| *k == key);
        assert!(!(press && at.is_some()), "{key:?} twice in {sent:?}");
        match at {
            Some(at) if !press => drop(down.remove(at)),
            _ if press => down.push(key),
            _ => {}
        }
    }
    down
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 4000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_change_in_the_middle_of_typing_is_a_fresh_start(
        from in 0..2usize, to in 0..2usize, before in typing(), after in typing()
    ) {
        let mut hands = Hands::new(profiles()[from].clone());
        hands.types(&before, Vec::new());
        drop(hands.bench.try_out(profiles()[to].clone(), 1));
        hands.bench.give(Order::Keep(std::sync::mpsc::channel().0));
        let sent = hands.sent();
        prop_assert_eq!(left(&sent), vec![], "{:?}", sent);

        // Fingers that are still down only go up; they mean nothing now.
        let held = hands.down.clone();
        hands.types(&after, Vec::new());
        let sent = hands.sent();
        let mut fresh = Hands::new(profiles()[to].clone());
        fresh.types(&after, held);
        prop_assert_eq!(&sent, &fresh.sent());

        // At the end every finger goes up.
        for this in hands.down.clone() {
            hands.toggle(this);
        }
        hands.bench.pass(2_000_000);
        let mut all = sent;
        all.extend(hands.sent());
        let down = left(&all);
        // A one-shot without a limit may wait for its key.
        prop_assert!(down.iter().all(|k| to == 1 && *k == key("LMeta")), "{:?}", down);
    }
}
