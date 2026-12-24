//! What must hold for every keymap and every way of typing.
#![allow(clippy::indexing_slicing)]

use std::sync::Arc;

use keyrx_engine::{
    Action, Block, Emit, Engine, Hold, Key, Keymap, LayerId, Micros, Rule, Silent, Term, Typing,
};
use proptest::prelude::*;

const LAYERS: u16 = 3;

fn key() -> impl Strategy<Value = Key> {
    // Letters, Shift and Ctrl.
    prop_oneof![(0u16..6).prop_map(Key), (0x100u16..0x103).prop_map(Key)]
}

fn layer() -> impl Strategy<Value = LayerId> {
    (0..LAYERS).prop_map(LayerId)
}

fn action() -> impl Strategy<Value = Action> {
    let hold = prop_oneof![layer().prop_map(Hold::Layer), key().prop_map(Hold::Key)];
    let typing = prop_oneof![Just(Typing::Decides), Just(Typing::Ignored)];
    prop_oneof![
        prop::collection::vec(key(), 1..3).prop_map(Action::Keys),
        prop::collection::vec(key(), 0..3).prop_map(Action::Type),
        layer().prop_map(Action::Layer),
        layer().prop_map(Action::Toggle),
        (prop::option::of(key()), hold, 0u64..300, typing).prop_map(
            |(tap, hold, limit, typing)| {
                Action::TapHold {
                    tap,
                    hold,
                    limit,
                    typing,
                }
            }
        ),
        ((0x100u16..0x103).prop_map(Key), 0u64..300)
            .prop_map(|(modifier, timeout)| Action::Once { modifier, timeout }),
    ]
}

fn keymap() -> impl Strategy<Value = Arc<Keymap>> {
    let term = (layer(), any::<bool>()).prop_map(|(id, on)| Term::Layer(id, on));
    let rule =
        (key(), prop::collection::vec(term, 0..2), action()).prop_map(|(key, when, action)| Rule {
            key,
            when,
            action,
            line: 0,
        });
    prop::collection::vec(rule, 0..16).prop_map(|rules| {
        Arc::new(Keymap {
            blocks: vec![Block::new("*".into(), rules)],
            layers: (0..LAYERS).map(|i| i.to_string()).collect(),
        })
    })
}

/// `(time since the last one, keyboard, key)`; a key that is down goes up.
type Typed = Vec<(Micros, usize, Key)>;

fn typed() -> impl Strategy<Value = Typed> {
    prop::collection::vec((0u64..200, 0usize..2, key()), 0..60)
}

/// Types `typed`, calling `advance` at the times in `ticks` too.
fn play(keymap: &Arc<Keymap>, typed: &Typed, ticks: &[Micros]) -> (Vec<Emit>, Engine) {
    let mut engine = Engine::new(Arc::clone(keymap));
    let keyboards = [
        engine.attach(vec!["a".into()]),
        engine.attach(vec!["b".into()]),
    ];
    let mut ticks: Vec<Micros> = ticks.to_vec();
    ticks.sort_unstable();
    let mut ticks = ticks.into_iter().peekable();
    let (mut out, mut down, mut now) = (Vec::new(), Vec::new(), 0);
    let mut events = Vec::new();
    for &(wait, keyboard, key) in typed {
        now += wait;
        let at = down.iter().position(|d| *d == (keyboard, key));
        match at {
            Some(at) => drop(down.remove(at)),
            None => down.push((keyboard, key)),
        }
        events.push((now, keyboard, key, at.is_none()));
    }
    for (keyboard, key) in down {
        now += 1;
        events.push((now, keyboard, key, false));
    }
    for (now, keyboard, key, press) in events {
        while let Some(tick) = ticks.next_if(|&t| t < now) {
            engine.advance(tick, &mut out, &mut Silent);
        }
        engine.key(now, keyboards[keyboard], key, press, &mut out, &mut Silent);
    }
    engine.advance(now + 1_000_000, &mut out, &mut Silent);
    (out, engine)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    /// How often, and how late, the host calls `advance` changes nothing.
    #[test]
    fn the_timer_of_the_host_does_not_matter(
        keymap in keymap(),
        typed in typed(),
        ticks in prop::collection::vec(0u64..12_000, 0..40),
    ) {
        prop_assert_eq!(play(&keymap, &typed, &[]).0, play(&keymap, &typed, &ticks).0);
    }

    /// When every key is up, nothing is held and no layer is stuck.
    #[test]
    fn nothing_stays_down(keymap in keymap(), typed in typed()) {
        let (out, engine) = play(&keymap, &typed, &[]);
        let endless = |r: &Rule| matches!(r.action, Action::Once { timeout: 0, .. });
        let toggles = |r: &Rule| matches!(r.action, Action::Toggle(_));
        let rules = keymap.blocks[0].rules();
        if !rules.iter().any(endless) {
            prop_assert_eq!(engine.held().count(), 0);
            let mut held: Vec<Key> = Vec::new();
            for emit in out {
                let at = held.iter().position(|k| *k == emit.key);
                prop_assert_eq!(at.is_none(), emit.press, "{:?} twice", emit);
                match at {
                    Some(at) => { held.remove(at); }
                    None => held.push(emit.key),
                }
            }
            prop_assert!(held.is_empty());
        }
        if !rules.iter().any(toggles) {
            prop_assert_eq!(engine.layers_on().count(), 0);
        }
    }
}
