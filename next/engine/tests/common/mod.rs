//! Made-up keymaps, made-up typing, and what came of it.
#![allow(clippy::indexing_slicing, dead_code)]

use std::sync::Arc;

use keyrx_engine::{
    Action, Block, Decision, DeviceId, Emit, Engine, Hand, Hold, Key, Keymap, LayerId, Micros,
    Modifier, Observer, Rule, Term, Typing, NEVER,
};
use proptest::prelude::*;

pub const LAYERS: u16 = 3;
pub const MODIFIERS: [Modifier; 2] = [Modifier::Shift, Modifier::Ctrl];

/// Letters, Shift and Ctrl. Two letters and one Shift come up mostly, so that
/// rules and typing meet, and a key often goes down again soon: with all keys
/// alike, a fault that needs that did not show in 200,000 cases.
pub fn key() -> impl Strategy<Value = Key> {
    prop_oneof![
        3 => (0u16..2).prop_map(Key),
        3 => Just(Key(0x100)),
        1 => (0u16..6).prop_map(Key),
        1 => (0x100u16..0x103).prop_map(Key),
    ]
}

pub fn layer() -> impl Strategy<Value = LayerId> {
    (0..LAYERS).prop_map(LayerId)
}

pub fn action() -> impl Strategy<Value = Action> {
    let hold = prop_oneof![layer().prop_map(Hold::Layer), key().prop_map(Hold::Key)];
    let typing = prop_oneof![
        Just(Typing::Decides),
        Just(Typing::AtOnce),
        Just(Typing::Ignored),
        Just(Typing::OtherHand),
    ];
    let limit = prop_oneof![5 => 0u64..300, 1 => Just(NEVER)];
    let pause = prop_oneof![2 => Just(0), 1 => 0u64..300];
    prop_oneof![
        prop::collection::vec(key(), 1..3).prop_map(Action::Keys),
        prop::collection::vec(key(), 1..3).prop_map(Action::Unshifted),
        prop::collection::vec(key(), 0..3).prop_map(Action::Type),
        layer().prop_map(Action::Layer),
        layer().prop_map(Action::Toggle),
        (
            prop::collection::vec(key(), 0..3),
            hold,
            limit,
            typing,
            pause
        )
            .prop_map(|(tap, hold, limit, typing, pause)| {
                Action::TapHold {
                    tap,
                    hold,
                    limit,
                    typing,
                    pause,
                }
            }),
        ((0x100u16..0x103).prop_map(Key), 0u64..300, 0u64..300).prop_map(
            |(modifier, timeout, limit)| Action::Once {
                modifier,
                timeout,
                limit,
            }
        ),
    ]
}

pub fn keymap() -> impl Strategy<Value = Arc<Keymap>> {
    let app = prop::sample::subsequence(vec!["mail", "game*"], 1..3);
    let app = app.prop_map(|names| names.into_iter().map(String::from).collect());
    let term = prop_oneof![
        3 => (layer(), any::<bool>()).prop_map(|(id, on)| Term::Layer(id, on)),
        1 => (app, any::<bool>()).prop_map(|(names, is)| Term::App(names, is)),
        1 => (prop::sample::select(MODIFIERS.to_vec()), any::<bool>()).prop_map(|(m, is)| Term::Held(m, is)),
    ];
    // Single keys and chords, which can overlap.
    let with = prop_oneof![
        1 => Just(Vec::new()),
        1 => prop::collection::vec(key(), 1..3),
    ];
    let when = prop::collection::vec(term, 0..2);
    let rule = (key(), with, when, action()).prop_map(|(key, mut with, when, action)| {
        with.retain(|k| *k != key);
        with.sort_unstable();
        with.dedup();
        Rule {
            key,
            with,
            when,
            action,
            line: 0,
        }
    });
    let hand = prop_oneof![Just(Hand::Left), Just(Hand::Right), Just(Hand::Either)];
    let hands = prop::collection::vec((key(), hand), 0..6);
    let rules = prop::collection::vec(rule, 0..16);
    (rules, hands, 0u64..150, any::<bool>()).prop_map(|(rules, hands, chord_time, exact)| {
        Arc::new(Keymap {
            blocks: vec![Block::new("*".into(), rules)
                .with_hands(hands)
                .with_chord_time(chord_time)
                .with_exact_modifiers(exact)],
            layers: (0..LAYERS).map(|i| i.to_string()).collect(),
        })
    })
}

/// `keymap` without what borrows a modifier for one key.
pub fn plain(keymap: &Keymap) -> Arc<Keymap> {
    let blocks = keymap.blocks.iter().map(|b| {
        let mut rules = b.rules().to_vec();
        for rule in &mut rules {
            if let Action::Unshifted(keys) = &rule.action {
                rule.action = Action::Keys(keys.clone());
            }
        }
        Block::new(b.pattern.clone(), rules)
            .with_hands(b.hands().to_vec())
            .with_chord_time(b.chord_time())
    });
    Arc::new(Keymap {
        blocks: blocks.collect(),
        layers: keymap.layers.clone(),
    })
}

/// How a key event differs from ordinary typing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Odd {
    /// Down if it was up, up if it was down.
    No,
    /// Auto-repeat: down again.
    Repeat,
    /// Up although it was not seen going down.
    Orphan,
    /// Its time is before the last one's.
    Late,
}

/// `(time since the last one, keyboard, key, oddity)`
pub type Typed = Vec<(Micros, usize, Key, Odd)>;

pub fn typed() -> impl Strategy<Value = Typed> {
    let odd = prop_oneof![
        12 => Just(Odd::No), 2 => Just(Odd::Repeat), 1 => Just(Odd::Orphan), 1 => Just(Odd::Late)
    ];
    let wait = prop_oneof![0u64..200, 0u64..20];
    let keyboard = prop_oneof![4 => Just(0usize), 1 => Just(1)];
    prop::collection::vec((wait, keyboard, key(), odd), 0..60)
}

/// Every key event of `typed`, and the releases that are still due.
pub fn events(typed: &Typed) -> Vec<(Micros, usize, Key, bool)> {
    let (mut down, mut now, mut events) = (Vec::new(), 0, Vec::new());
    for &(wait, keyboard, key, odd) in typed {
        now += wait;
        let at = down.iter().position(|d| *d == (keyboard, key));
        let press = match (odd, at) {
            (Odd::Repeat, Some(_)) => true,
            (Odd::Orphan, None) => false,
            (_, Some(at)) => {
                down.remove(at);
                false
            }
            (_, None) => {
                down.push((keyboard, key));
                true
            }
        };
        let at = if odd == Odd::Late {
            now.saturating_sub(150)
        } else {
            now
        };
        events.push((at, keyboard, key, press));
    }
    for (keyboard, key) in down {
        now += 1;
        events.push((now, keyboard, key, false));
    }
    events
}

pub fn engine(keymap: &Arc<Keymap>) -> (Engine, [DeviceId; 2]) {
    let mut engine = Engine::new(Arc::clone(keymap));
    let one = engine.attach(vec!["a".into()]);
    let two = engine.attach(vec!["b".into()]);
    (engine, [one, two])
}

/// The application that comes to the front just before a key event, if any:
/// chance enough in the time since the last one.
pub fn app_before(wait: Micros) -> Option<Option<&'static [&'static str]>> {
    match wait % 8 {
        0 => Some(Some(&[])),
        1 => Some(Some(&["mail"])),
        2 => Some(Some(&["Game 2", "window"])),
        3 => Some(None),
        _ => None,
    }
}

/// Types `typed`, calling `advance` at the times in `ticks` too, while
/// applications come to the front.
pub fn play(
    keymap: &Arc<Keymap>,
    typed: &Typed,
    ticks: &[Micros],
    notes: &mut Notes,
) -> (Vec<Emit>, Engine) {
    let (mut engine, keyboards) = engine(keymap);
    let mut ticks: Vec<Micros> = ticks.to_vec();
    ticks.sort_unstable();
    let mut ticks = ticks.into_iter().peekable();
    let (mut out, mut last) = (Vec::new(), 0);
    let waits = typed.iter().map(|t| t.0).chain(std::iter::repeat(3));
    for ((now, keyboard, key, press), wait) in events(typed).into_iter().zip(waits) {
        while let Some(tick) = ticks.next_if(|&t| t < now) {
            engine.advance(tick, &mut out, notes);
        }
        if let Some(names) = app_before(wait) {
            let names: Option<Vec<String>> =
                names.map(|names| names.iter().map(|&n| n.into()).collect());
            engine.set_app(now, names.as_deref(), &mut out, notes);
        }
        engine.key(now, keyboards[keyboard], key, press, &mut out, notes);
        last = now;
    }
    engine.advance(last + 1_000_000, &mut out, notes);
    (out, engine)
}

/// Every decision, in order.
#[derive(Default)]
pub struct Notes(pub Vec<(DeviceId, Decision)>);

impl Observer for Notes {
    const ON: bool = true;
    fn note(&mut self, _: Micros, device: DeviceId, decision: Decision) {
        self.0.push((device, decision));
    }
}

/// What was pressed and not released, or the first emit that makes no sense.
pub fn left_down(out: &[Emit]) -> Result<Vec<Key>, Emit> {
    let mut held: Vec<Key> = Vec::new();
    for emit in out {
        match (held.iter().position(|k| *k == emit.key), emit.press) {
            (Some(at), false) => drop(held.remove(at)),
            (None, true) => held.push(emit.key),
            // A key that was down before the engine started goes up.
            (None, false) => {}
            (Some(_), true) => return Err(*emit),
        }
    }
    Ok(held)
}

/// Keys sent, pressed or released, between two decisions of one key event.
pub fn sent(notes: &[(DeviceId, Decision)]) -> Vec<(Key, bool)> {
    let same_event = notes.iter().take_while(|(_, d)| {
        !matches!(
            d,
            Decision::Input { .. }
                | Decision::Waits { .. }
                | Decision::Resumes { .. }
                | Decision::Unlatched { .. }
                | Decision::Decided { .. }
                | Decision::Rolled { .. }
                | Decision::Alone { .. }
                | Decision::Joins { .. }
                | Decision::Chord { .. }
        )
    });
    same_event
        .filter_map(|(_, d)| match d {
            Decision::Sent { key, press } | Decision::Shared { key, press } => Some((*key, *press)),
            _ => None,
        })
        .collect()
}
