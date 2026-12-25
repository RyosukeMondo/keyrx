//! Whatever happens, at the end no key is left down for the desktop.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{key, profile, Bench};
use keyrx_host::facts::facts;
use keyrx_host::fake::left_down;
use keyrx_host::orders::{InFront, Order, Profile};
use keyrx_host::os::{Signal, State};
use keyrx_host::protocol::Presence;
use keyrx_host::Os;
use keyrx_journal::{explain, replay, Language};
use proptest::prelude::*;

const KEYS: [&str; 7] = ["A", "Space", "F", "LCtrl", "RCtrl", "Escape", "Enter"];

fn profiles() -> [Profile; 3] {
    [
        profile("simple", "A = \"B\"\nF = \"LCtrl+C\""),
        profile(
            "holds",
            r#"Space = { tap = "Space", hold_layer = "nav", after = 200 }
F = { tap = "F", hold = "LShift", after = 150 }
A = { once = "LShift", within = 300 }
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
A = "Left"
Enter = { type = ["X", "Y"] }"#,
        ),
        profile(
            "hostile",
            "Escape = \"A\"\nLCtrl = \"F\"\nRCtrl = \"F\"\nEnter = \"Space\"",
        ),
    ]
}

#[derive(Clone, Debug)]
enum Act {
    Key(usize, usize, bool),
    Unnamed(usize, bool),
    /// Time passes and the service wakes up when it asked to.
    Pass(u64),
    /// Time passes and the service gets no chance to run.
    Stall(u64),
    Unplug(usize),
    Plug(usize),
    Use(usize),
    Keep,
    Gone,
    Pause,
    Resume,
    Record,
    Here(bool),
    PlainKeys(bool),
    App(bool),
    Turn,
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        20 => (0..2usize, 0..KEYS.len(), any::<bool>()).prop_map(|(k, n, p)| Act::Key(k, n, p)),
        1 => (0..2usize, any::<bool>()).prop_map(|(k, p)| Act::Unnamed(k, p)),
        8 => (0..400_000u64).prop_map(Act::Pass),
        2 => (0..4_000_000u64).prop_map(Act::Pass),
        3 => (0..400_000u64).prop_map(Act::Stall),
        1 => (0..2usize).prop_map(Act::Unplug),
        2 => (0..2usize).prop_map(Act::Plug),
        1 => (0..3usize).prop_map(Act::Use),
        1 => Just(Act::Keep),
        1 => Just(Act::Gone),
        1 => Just(Act::Pause),
        2 => Just(Act::Resume),
        2 => Just(Act::Record),
        1 => any::<bool>().prop_map(Act::Here),
        1 => any::<bool>().prop_map(Act::PlainKeys),
        1 => any::<bool>().prop_map(Act::App),
        10 => Just(Act::Turn),
    ]
}

fn run(start: usize, acts: &[Act]) -> (Bench, [Option<keyrx_host::os::KeyboardId>; 2]) {
    let mut b = Bench::new(Some(profiles()[start].clone()));
    let names = ["kbd", "two"];
    let mut plugged = names.map(|n| Some(b.plug(n)));
    for act in acts {
        match *act {
            Act::Key(k, n, press) => {
                if let Some(id) = plugged[k] {
                    b.computer.key(id, key(KEYS[n]), press);
                }
            }
            Act::Unnamed(k, press) => {
                let (code, down) = (224, State::Down);
                let state = if press { down } else { State::Up };
                if let Some(id) = plugged[k].filter(|&id| b.computer.is_taken(id)) {
                    b.computer.other(id, Signal::Unnamed { code, state });
                }
            }
            Act::Pass(time) => b.pass(time),
            Act::Stall(time) => b.computer.pass(time),
            Act::Unplug(k) => plugged[k].take().into_iter().for_each(|id| {
                b.computer.unplug(id);
            }),
            Act::Plug(k) if plugged[k].is_none() => {
                plugged[k] = Some(b.computer.plug(&[names[k]]));
            }
            Act::Use(p) => drop(b.try_out(profiles()[p].clone(), 1)),
            Act::Keep => b.give(Order::Keep(std::sync::mpsc::channel().0)),
            Act::Gone => b.give(Order::Gone(1)),
            Act::Pause => b.give(Order::Pause),
            Act::Resume => b.give(Order::Resume),
            Act::Record => drop(b.ask_to_record(1)),
            Act::Here(true) => b.give(Order::Session(Presence::Present)),
            Act::Here(false) => b.give(Order::Session(Presence::Away)),
            Act::PlainKeys(on) => b.give(Order::PlainKeys(on, 2)),
            Act::App(on) => {
                let names = on.then(|| "game".to_owned()).into_iter().collect();
                b.give(Order::App {
                    now: InFront {
                        names,
                        because: None,
                    },
                    owner: 2,
                    program: String::new(),
                    reply: std::sync::mpsc::channel().0,
                });
            }
            Act::Turn => b.turn(),
            Act::Plug(_) => {}
        }
    }
    (b, plugged)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 5000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn stopping_at_any_moment_leaves_nothing_down(
        start in 0..3usize, acts in prop::collection::vec(act(), 0..60)
    ) {
        let (mut b, plugged) = run(start, &acts);
        b.desk.give(Order::Stop);
        b.service.run().unwrap();
        // Fingers still on the keys type into the desktop from now on.
        for id in plugged.into_iter().flatten() {
            prop_assert!(!b.computer.is_taken(id));
            KEYS.iter().for_each(|n| b.computer.key(id, key(n), false));
        }
        let left = left_down(&b.computer.typed());
        prop_assert!(left.iter().all(|s| matches!(s, Signal::Unnamed { .. })), "{left:?}");
        prop_assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn when_all_fingers_are_up_nothing_is_down(
        start in 0..3usize, acts in prop::collection::vec(act(), 0..60)
    ) {
        let (mut b, plugged) = run(start, &acts);
        for (at, id) in plugged.into_iter().enumerate() {
            if let Some(id) = id {
                KEYS.iter().for_each(|n| b.computer.key(id, key(n), false));
                let (code, state) = (224, State::Up);
                b.computer.other(id, Signal::Unnamed { code, state });
                prop_assert!(at < 2);
            }
        }
        b.pass(20_000_000);
        let left = left_down(&b.computer.typed());
        prop_assert!(left.is_empty(), "{left:?}");
    }

    /// Reading late changes when keys are sent, never which.
    #[test]
    fn a_slow_machine_sends_the_same_keys(
        start in 0..3usize,
        typing in prop::collection::vec((0..3usize, any::<bool>(), 0..300_000u64), 1..60),
        stalls in prop::collection::vec(any::<bool>(), 60)
    ) {
        let sent = |stall: bool| {
            let mut b = Bench::new(Some(profiles()[start].clone()));
            let id = b.plug("kbd");
            for (at, (n, press, time)) in typing.iter().enumerate() {
                b.computer.key(id, key(KEYS[*n]), *press);
                if stall && stalls[at] {
                    b.computer.pass(*time);
                } else {
                    b.pass(*time);
                }
            }
            b.pass(1_000_000);
            b.typed()
        };
        prop_assert_eq!(sent(false), sent(true));
    }
}

proptest! {
    /// Programs put the two side by side.
    #[test]
    fn facts_are_about_the_same_presses_as_the_cards(
        start in 0..3usize,
        typing in prop::collection::vec((0..2usize, 0..7usize, any::<bool>(), 0..250_000u64), 1..60),
    ) {
        let mut b = Bench::new(Some(profiles()[start].clone()));
        let ids = ["kbd", "two"].map(|n| b.plug(n));
        b.record(ids[0]);
        for (k, n, press, time) in typing {
            b.computer.key(ids[k], key(KEYS[n]), press);
            b.pass(time);
        }
        // The emergency keys ended it.
        let Some(recorded) = b.recorded(1) else { return Ok(()) };
        let recording = recorded.now.recording;
        let loaded = recorded.now.profile.unwrap().loaded;
        let handled = replay(&recording, &loaded.keymap);
        let cards = explain(&recording, &handled, &loaded.keymap, Language::English);
        let facts = facts(&recording, &handled, &loaded.keymap);
        prop_assert_eq!(cards.len(), facts.len());
        for (card, facts) in cards.iter().zip(&facts) {
            let presses = |f: &&serde_json::Value| {
                f["what"] == "input" && f["press"] == true && f["key"] == card.key.as_str()
            };
            prop_assert!(facts.iter().filter(presses).count() == 1, "{card:?} {facts:?}");
            let sent = facts.iter().filter(|f| f["what"] == "sent" && f["press"] == true);
            let sent: Vec<_> = sent.map(|f| f["key"].as_str().unwrap().to_owned()).collect();
            prop_assert_eq!(&card.sent, &sent);
        }
    }
}

#[test]
fn the_pretend_computer_has_a_waker() {
    let b = Bench::new(None);
    (b.computer.waker())();
}
