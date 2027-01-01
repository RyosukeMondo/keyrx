//! Every sentence of every explanation, in both languages, against what
//! really happened: the bare list of key events, the rules, and what the
//! engine sent. Nothing here knows the engine's reasons.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod checks;
mod chords;
mod table;
mod typing;
mod world;

use std::collections::BTreeMap;
use std::sync::Mutex;

use keyrx_journal::facts::facts;
use keyrx_journal::{explain, replay_until, Card, Language, Recording};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

use table::{read, Said, SENTENCES};
use world::World;

/// The first two need 32 keys down. The others come once in about 100,000 cases
/// and are examples in `tests/reasons.rs`.
const TOO_RARE: [&str; 4] = ["hold_many", "alone_many", "still_chord", "alone_taken"];

/// The sentences of a card: the answer, and the steps with their times.
struct Told {
    because: Vec<Said>,
    steps: Vec<(u64, Said)>,
}

fn told(card: &Card, japanese: bool) -> Told {
    let read = |text: &str| read(text, japanese).unwrap_or_else(|| panic!("unknown: {text}"));
    let step = |s: &keyrx_journal::Step| (s.at, read(&s.text).remove(0));
    Told {
        because: read(&card.because),
        steps: card.steps.iter().map(step).collect(),
    }
}

/// Whether everything said about `recording` at `now` is true; counts what was
/// said.
fn is_true(
    (recording, now): &(Recording, u64),
    keymap: &std::sync::Arc<keyrx_engine::Keymap>,
    seen: &Seen,
) -> Result<(), TestCaseError> {
    let handled = replay_until(recording, keymap, *now);
    let cards = explain(recording, &handled, keymap, Language::English);
    let world = World::new(recording, keymap, *now);
    prop_assert_eq!(cards.len(), world.presses.len());
    let all: Vec<Told> = cards.iter().map(|c| told(c, false)).collect();
    let japanese = explain(recording, &handled, keymap, Language::Japanese);
    for ((card, other), en) in cards.iter().zip(&japanese).zip(&all) {
        let ja = told(other, true);
        prop_assert_eq!(&en.because, &ja.because, "{:?} {:?}", card, other);
        prop_assert_eq!(&en.steps, &ja.steps);
    }
    for (at, card) in cards.iter().enumerate() {
        let me = &world.presses[at];
        prop_assert_eq!((&*card.key, card.keyboard), (me.name(), me.keyboard));
        prop_assert_eq!(
            (card.pressed, card.released),
            (me.down, me.up),
            "{:?}",
            card
        );
        let judge = checks::Judge {
            world: &world,
            all: &all,
            cards: &cards,
            at,
        };
        let because = all[at].because.iter().map(|said| (None, said));
        let steps = all[at].steps.iter().map(|(at, said)| (Some(*at), said));
        for (when, said) in because.chain(steps) {
            *seen.lock().unwrap().entry(said.name).or_default() += 1;
            prop_assert!(
                judge.holds(when, said),
                "FALSE {:?} at {:?}\n{:#?}\nall presses {:#?}",
                said,
                when,
                card,
                world.presses
            );
        }
        judge.together()?;
    }
    world.sent_is_told(&cards)?;
    world.facts_are_in_order(&facts(recording, &handled, keymap))
}

type Seen = Mutex<BTreeMap<&'static str, usize>>;

fn check(mut runner: TestRunner) -> Seen {
    let seen = Seen::default();
    let typed = (typing::keymap(), typing::recording());
    let result = runner.run(&typed, |(keymap, recording)| {
        is_true(&recording, &keymap, &seen)
    });
    if let Err(error) = result {
        panic!("{error}");
    }
    println!("{:?}", seen.lock().unwrap());
    seen
}

fn config(cases: u32) -> Config {
    Config {
        cases,
        failure_persistence: None,
        max_shrink_iters: 20_000,
        ..Config::default()
    }
}

/// `KEYRX_CASES=1000000` looks further.
#[test]
fn every_sentence_is_true() {
    let cases = std::env::var("KEYRX_CASES").ok();
    let cases = cases.and_then(|n| n.parse().ok()).unwrap_or(5000);
    check(TestRunner::new(config(cases)));
}

/// The same with typing that does not change from run to run, so that a new
/// sentence nobody checks is always noticed.
#[test]
fn every_sentence_is_said() {
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let seen = check(TestRunner::new_with_rng(config(20_000), rng));
    let seen = seen.into_inner().unwrap();
    for (name, ..) in SENTENCES.iter().filter(|s| !TOO_RARE.contains(&s.0)) {
        assert!(seen.contains_key(name), "never said: {name}");
    }
}

#[test]
fn two_keyboards_rolling_at_the_same_instant() {
    use keyrx_engine::{Action, Block, Hold, Key, Keymap, LayerId, Rule, Typing};
    use keyrx_journal::{Event, What};
    let key = |s| Key::from_name(s).unwrap();
    let rule = |name, line, tap, limit, pause| Rule {
        key: key(name),
        line,
        with: vec![],
        when: vec![],
        action: Action::TapHold {
            tap,
            hold: Hold::Layer(LayerId(0)),
            limit,
            typing: Typing::AtOnce,
            pause,
        },
    };
    let rules = vec![
        rule("Space", 1, vec![key("A")], 0, 38229),
        rule("RCtrl", 2, vec![], 1, 0),
    ];
    let map = std::sync::Arc::new(Keymap {
        blocks: vec![Block::new("*".into(), rules).with_chord_time(1)],
        layers: vec!["nav".into(), "sym".into()],
    });
    let event = |at, keyboard, name, press| Event {
        at,
        what: What::Key {
            keyboard,
            key: key(name),
            press,
        },
    };
    let input = Recording {
        keyboards: vec![vec!["USB pad".into()], vec!["other".into()]],
        events: vec![
            event(0, 0, "Space", true),
            event(172, 0, "RCtrl", true),
            event(172, 0, "Space", false),
            event(173, 0, "Space", true),
            event(173, 1, "RCtrl", true),
            event(173, 0, "RCtrl", false),
        ],
        ..Recording::default()
    };
    is_true(&(input, u64::MAX), &map, &Seen::default()).unwrap();
}
