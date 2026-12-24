//! What a key means is settled by what was down when it was pressed, however
//! late it is decided: checked against a model that knows only the order of
//! presses and releases and which tap-hold keys became a hold.
#![allow(clippy::indexing_slicing, clippy::expect_used)]

use std::sync::Arc;

use keyrx_engine::{
    Action, Block, Decision, DeviceId, Emit, Engine, Hold, Key, Keymap, LayerId, Micros, Outcome,
    Rule, Term, Typing,
};
use proptest::prelude::*;

const SHIFTS: [Key; 2] = [Key(0x100), Key(0x101)];
/// Letters without a rule of their own, then tap-hold keys.
const PLAIN: u16 = 4;
const ALL: u16 = 8;
/// What a letter types on the layer.
const ON_LAYER: u16 = 0x230;
const KEYBOARDS: u16 = 1;

/// What a tap-hold key does, its limit, and whether typing decides.
type Setting = (Hold, Micros, bool);

fn setting() -> impl Strategy<Value = Setting> {
    let hold = prop_oneof![
        Just(Hold::Layer(LayerId(0))),
        (0x102u16..0x105).prop_map(|k| Hold::Key(Key(k))),
    ];
    (hold, 1u64..300, any::<bool>())
}

fn keymap(settings: &[Setting]) -> Arc<Keymap> {
    let rule = |key, when, action| Rule {
        key: Key(key),
        when,
        action,
        line: 0,
    };
    let on = || vec![Term::Layer(LayerId(0), true)];
    let plain = (0..PLAIN).map(|k| rule(k, on(), Action::Keys(vec![Key(ON_LAYER + k)])));
    let holds = (PLAIN..)
        .zip(settings)
        .map(|(key, &(hold, limit, decides))| {
            let typing = if decides {
                Typing::Decides
            } else {
                Typing::Ignored
            };
            let tap = Some(Key(key));
            let action = Action::TapHold {
                tap,
                hold,
                limit,
                typing,
            };
            rule(key, Vec::new(), action)
        });
    Arc::new(Keymap {
        blocks: vec![Block::new("*".into(), plain.chain(holds).collect())],
        layers: vec!["one".into()],
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Typed {
    at: Micros,
    keyboard: u16,
    key: Key,
    press: bool,
}

/// Every key goes down and up in turn; all are up at the end.
fn typing() -> impl Strategy<Value = Vec<Typed>> {
    let key = prop_oneof![
        4 => (0..ALL).prop_map(Key),
        2 => prop::sample::select(SHIFTS.to_vec()),
    ];
    prop::collection::vec((0u64..150, 0..KEYBOARDS, key), 0..40).prop_map(|presses| {
        let (mut now, mut down, mut all) = (0, Vec::new(), Vec::new());
        for (wait, keyboard, key) in presses {
            now += wait;
            let was = down.iter().position(|d| *d == (keyboard, key));
            match was {
                Some(at) => drop(down.remove(at)),
                None => down.push((keyboard, key)),
            }
            all.push(Typed {
                at: now,
                keyboard,
                key,
                press: was.is_none(),
            });
        }
        for (keyboard, key) in down {
            now += 1;
            all.push(Typed {
                at: now,
                keyboard,
                key,
                press: false,
            });
        }
        all
    })
}

/// What was sent, and the outcome of each tap-hold press in order.
fn play(keymap: &Arc<Keymap>, typing: &[Typed]) -> (Vec<Emit>, Vec<Outcome>) {
    let mut engine = Engine::new(Arc::clone(keymap));
    for _ in 0..KEYBOARDS {
        engine.attach(vec!["k".into()]);
    }
    let (mut out, mut outcomes) = (Vec::new(), Vec::new());
    let mut note = |_: Micros, _: DeviceId, decision: Decision| {
        if let Decision::Decided { outcome, .. } = decision {
            outcomes.push(outcome);
        }
    };
    for t in typing {
        engine.key(
            t.at,
            DeviceId(t.keyboard),
            t.key,
            t.press,
            &mut out,
            &mut note,
        );
    }
    engine.advance(1_000_000, &mut out, &mut note);
    (out, outcomes)
}

/// Each letter sent, with the modifiers the computer saw down.
fn letters(sent: &[Emit]) -> Vec<(Key, Vec<Key>)> {
    let (mut held, mut letters) = (Vec::new(), Vec::new());
    for emit in sent {
        if !emit.key.is_modifier() {
            if emit.press {
                letters.push((emit.key, held.clone()));
            }
        } else if emit.press {
            held.push(emit.key);
            held.sort_unstable();
        } else {
            held.retain(|k| *k != emit.key);
        }
    }
    letters
}

/// What should be sent, from the order of the events and the outcomes alone.
fn expected(settings: &[Setting], typing: &[Typed], outcomes: &[Outcome]) -> Vec<(Key, Vec<Key>)> {
    let mut outcomes = outcomes.iter();
    let mut down: Vec<(Typed, Option<Hold>)> = Vec::new();
    let mut letters = Vec::new();
    for event in typing {
        let same = |d: &Typed| (d.keyboard, d.key) == (event.keyboard, event.key);
        if !event.press {
            down.retain(|(d, _)| !same(d));
            continue;
        }
        let setting = event.key.0.checked_sub(PLAIN).map(usize::from);
        let setting = setting.and_then(|at| settings.get(at));
        let hold = match setting {
            _ if event.key.is_modifier() => Some(Hold::Key(event.key)),
            Some(&(hold, ..)) => {
                let outcome = outcomes.next().expect("each tap-hold press is decided");
                (*outcome == Outcome::Hold).then_some(hold)
            }
            None => None,
        };
        if hold.is_none() {
            let holds = down.iter().filter_map(|(_, hold)| *hold);
            let mut modifiers: Vec<Key> = holds
                .clone()
                .filter_map(|hold| match hold {
                    Hold::Key(key) => Some(key),
                    Hold::Layer(_) => None,
                })
                .collect();
            modifiers.sort_unstable();
            modifiers.dedup();
            let layer = holds.into_iter().any(|h| matches!(h, Hold::Layer(_)));
            let key = if layer && setting.is_none() {
                Key(ON_LAYER + event.key.0)
            } else {
                event.key
            };
            letters.push((key, modifiers));
        }
        down.push((*event, hold));
    }
    letters
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6000))]

    /// The modifiers on a typed key, and the layer it is typed on, are those
    /// that were down when it was pressed.
    #[test]
    fn a_key_means_what_it_meant_when_it_was_pressed(
        settings in prop::collection::vec(setting(), usize::from(ALL - PLAIN)),
        typing in typing(),
    ) {
        let (sent, outcomes) = play(&keymap(&settings), &typing);
        prop_assert_eq!(letters(&sent), expected(&settings, &typing, &outcomes));
    }
}
