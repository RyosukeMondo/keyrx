//! Made-up rules and typing: few keys and short gaps, so that they meet.

use std::sync::Arc;

use keyrx_engine::{Action, Block, Hand, Hold, Key, Keymap, LayerId, Rule, Term, Typing, NEVER};
use keyrx_journal::{Event, InputMethod, Recording, What};
use proptest::prelude::*;

const KEYS: [&str; 7] = ["A", "S", "J", "K", "Space", "LShift", "RCtrl"];
const MODIFIERS: [&str; 4] = ["LShift", "RShift", "LCtrl", "LAlt"];

fn named(name: &str) -> Key {
    Key::from_name(name).unwrap()
}

fn key() -> impl Strategy<Value = Key> {
    prop::sample::select(&KEYS[..]).prop_map(named)
}

fn modifier() -> impl Strategy<Value = Key> {
    prop::sample::select(&MODIFIERS[..]).prop_map(named)
}

fn layer() -> impl Strategy<Value = LayerId> {
    (0u16..2).prop_map(LayerId)
}

/// Odd microseconds, since numbers are written rounded.
fn time(most: u64) -> impl Strategy<Value = u64> {
    prop_oneof![1 => Just(0), 9 => 0..most]
}

fn action() -> impl Strategy<Value = Action> {
    let hold = prop_oneof![
        3 => layer().prop_map(Hold::Layer),
        1 => modifier().prop_map(Hold::Key),
        1 => key().prop_map(Hold::Key),
    ];
    let typing = prop_oneof![
        1 => Just(Typing::Decides),
        1 => Just(Typing::Ignored),
        1 => Just(Typing::AtOnce),
        2 => Just(Typing::OtherHand),
    ];
    let tap = prop_oneof![1 => Just(Vec::new()), 3 => key().prop_map(|k| vec![k]), 1 => (modifier(), key()).prop_map(|(m, k)| vec![m, k])];
    let tap_hold = (
        tap,
        hold,
        prop_oneof![4 => time(200_000), 1 => Just(NEVER)],
        typing,
        time(100_000),
    );
    prop_oneof![
        1 => key().prop_map(|k| Action::Keys(vec![k])),
        1 => modifier().prop_map(|k| Action::Keys(vec![k])),
        1 => (modifier(), key()).prop_filter("one key", |(a, b)| a != b).prop_map(|(a, b)| Action::Keys(vec![a, b])),
        1 => prop::collection::vec(key(), 0..4).prop_map(Action::Type),
        2 => layer().prop_map(Action::Layer),
        1 => layer().prop_map(Action::Toggle),
        5 => tap_hold.prop_map(|(tap, hold, limit, typing, pause)| Action::TapHold { tap, hold, limit, typing, pause }),
        2 => (modifier(), time(200_000), time(200_000)).prop_map(|(modifier, timeout, limit)| Action::Once { modifier, timeout, limit }),
    ]
}

fn condition() -> impl Strategy<Value = Term> {
    prop_oneof![
        6 => (layer(), prop::bool::weighted(0.7)).prop_map(|(id, on)| Term::Layer(id, on)),
        1 => any::<bool>().prop_map(Term::Ime),
        1 => Just(Term::Device("*pad*".into())),
        1 => any::<bool>().prop_map(|is| Term::App(vec!["mail".into()], is)),
    ]
}

/// The rule with number N is in line N + 1.
pub fn keymap() -> impl Strategy<Value = Arc<Keymap>> {
    let with = prop_oneof![1 => Just(Vec::new()), 1 => prop::collection::vec(key(), 1..4)];
    let rule = (
        key(),
        with,
        prop::collection::vec(condition(), 0..2),
        action(),
    );
    let hand = prop::sample::select(vec![Hand::Left, Hand::Right, Hand::Either]);
    let hands = prop::collection::vec((key(), hand), 0..3);
    let rules = prop::collection::vec(rule, 0..12);
    let more = prop::collection::vec(key(), 0..4);
    (rules, more, hands, 1..100_000u64).prop_map(|(mut rules, more, hands, within)| {
        // Chords that have all keys of another one and some more.
        let of = |r: &&(Key, Vec<Key>, Vec<Term>, Action)| !r.1.is_empty();
        if let Some((key, with, _, action)) = rules.iter().find(of).filter(|_| more.len() > 1) {
            let with = [&with[..], &more].concat();
            rules.push((*key, with, Vec::new(), action.clone()));
        }
        let rules = rules.into_iter().zip(1..);
        let rules = rules.map(|((key, mut with, when, action), line)| {
            with.retain(|k| *k != key);
            if matches!(action, Action::TapHold { .. } | Action::Once { .. }) {
                with.clear(); // A chord cannot do that.
            }
            with.sort_unstable();
            with.dedup();
            Rule {
                key,
                with,
                when,
                action,
                line,
            }
        });
        let block = Block::new("*".into(), rules.collect());
        Arc::new(Keymap {
            blocks: vec![block.with_hands(hands).with_chord_time(within)],
            layers: vec!["nav".into(), "sym".into()],
        })
    })
}

#[derive(Clone, Copy, Debug)]
enum Do {
    /// Down if it is up, up if it is down.
    Key(u16, Key),
    /// Down again.
    Repeat(u16),
    /// Mail is in front, something else is, or it is not known.
    App(Option<bool>),
    Ime(bool),
    Unplug(u16),
}

/// Typing on two keyboards, and when somebody looks at it: at once or after
/// everything is decided. Some keys are down before it begins.
pub fn recording() -> impl Strategy<Value = (Recording, u64)> {
    let board = || prop_oneof![5 => Just(0u16), 1 => Just(1)];
    let one = prop_oneof![
        40 => (board(), key()).prop_map(|(b, k)| Do::Key(b, k)),
        3 => board().prop_map(Do::Repeat),
        1 => any::<Option<bool>>().prop_map(Do::App),
        1 => any::<bool>().prop_map(Do::Ime),
        1 => board().prop_map(Do::Unplug),
    ];
    let wait = prop_oneof![2 => Just(0u64), 8 => 0u64..30_000, 2 => 0u64..250_000];
    let before = prop::collection::vec((board(), key()), 0..3);
    let typed = prop::collection::vec((wait, one), 0..50);
    let at_once = prop::bool::weighted(0.1);
    (before, typed, any::<bool>(), at_once).prop_map(|(down, typed, all_up, at_once)| {
        let recording = Recording {
            keyboards: vec![vec!["USB pad".into()], vec!["other".into()]],
            events: events(down, typed, all_up),
            ..Recording::default()
        };
        let last = recording.events.last().filter(|_| at_once);
        let now = last.map_or(u64::MAX, |e| e.at);
        (recording, now)
    })
}

fn events(mut down: Vec<(u16, Key)>, typed: Vec<(u64, Do)>, all_up: bool) -> Vec<Event> {
    down.sort_unstable();
    down.dedup();
    let (mut now, mut gone, mut all) = (0, Vec::new(), Vec::new());
    for (wait, what) in typed {
        now += wait;
        let what = match what {
            Do::Key(keyboard, _) | Do::Repeat(keyboard) | Do::Unplug(keyboard)
                if gone.contains(&keyboard) =>
            {
                continue
            }
            Do::Key(keyboard, key) => {
                let at = down.iter().position(|d| *d == (keyboard, key));
                match at {
                    Some(at) => drop(down.remove(at)),
                    None => down.push((keyboard, key)),
                }
                What::Key {
                    keyboard,
                    key,
                    press: at.is_none(),
                }
            }
            Do::Repeat(on) => {
                // Only the last key repeats, if it was seen going down.
                let seen = |k: Key| {
                    all.iter().any(|e: &Event| matches!(e.what, What::Key { keyboard, key, press: true } if (keyboard, key) == (on, k)))
                };
                let last = down.iter().rev().find(|d| d.0 == on && seen(d.1));
                let Some(&(keyboard, key)) = last else {
                    continue;
                };
                What::Key {
                    keyboard,
                    key,
                    press: true,
                }
            }
            Do::App(mail) => What::App(mail.map(|mail| {
                let mail = mail.then(|| "mail".into());
                mail.into_iter().collect()
            })),
            Do::Ime(on) => What::InputMethod(InputMethod {
                on,
                language: "ja".into(),
            }),
            Do::Unplug(keyboard) => {
                gone.push(keyboard);
                down.retain(|d| d.0 != keyboard);
                What::Unplugged { keyboard }
            }
        };
        all.push(Event { at: now, what });
    }
    for (keyboard, key) in down.into_iter().filter(|_| all_up) {
        now += 1000;
        all.push(Event {
            at: now,
            what: What::Key {
                keyboard,
                key,
                press: false,
            },
        });
    }
    all
}
