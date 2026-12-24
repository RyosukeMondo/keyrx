//! What must hold for every keymap and every way of typing.
#![allow(clippy::indexing_slicing)]

use std::sync::Arc;

use keyrx_engine::{
    Action, Block, Decision, DeviceId, Emit, Engine, Hold, Key, Keymap, LayerId, Micros, Observer,
    Outcome, Rule, Silent, Term, Typing,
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
        ((0x100u16..0x103).prop_map(Key), 0u64..300, 0u64..300).prop_map(
            |(modifier, timeout, limit)| Action::Once {
                modifier,
                timeout,
                limit,
            }
        ),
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

/// How a key event differs from ordinary typing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Odd {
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
type Typed = Vec<(Micros, usize, Key, Odd)>;

fn typed() -> impl Strategy<Value = Typed> {
    let odd = prop_oneof![
        12 => Just(Odd::No), 2 => Just(Odd::Repeat), 1 => Just(Odd::Orphan), 1 => Just(Odd::Late)
    ];
    prop::collection::vec((0u64..200, 0usize..2, key(), odd), 0..60)
}

/// Every key event of `typed`, and the releases that are still due.
fn events(typed: &Typed) -> Vec<(Micros, usize, Key, bool)> {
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

fn engine(keymap: &Arc<Keymap>) -> (Engine, [DeviceId; 2]) {
    let mut engine = Engine::new(Arc::clone(keymap));
    let one = engine.attach(vec!["a".into()]);
    let two = engine.attach(vec!["b".into()]);
    (engine, [one, two])
}

/// Types `typed`, calling `advance` at the times in `ticks` too.
fn play(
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
    for (now, keyboard, key, press) in events(typed) {
        while let Some(tick) = ticks.next_if(|&t| t < now) {
            engine.advance(tick, &mut out, notes);
        }
        engine.key(now, keyboards[keyboard], key, press, &mut out, notes);
        last = now;
    }
    engine.advance(last + 1_000_000, &mut out, notes);
    (out, engine)
}

/// Every decision, in order.
#[derive(Default)]
struct Notes(Vec<(DeviceId, Decision)>);

impl Observer for Notes {
    const ON: bool = true;
    fn note(&mut self, _: Micros, device: DeviceId, decision: Decision) {
        self.0.push((device, decision));
    }
}

/// What was pressed and not released, or the first emit that makes no sense.
fn left_down(out: &[Emit]) -> Result<Vec<Key>, Emit> {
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
fn sent(notes: &[(DeviceId, Decision)]) -> Vec<(Key, bool)> {
    let same_event = notes.iter().take_while(|(_, d)| {
        !matches!(
            d,
            Decision::Input { .. }
                | Decision::Waits { .. }
                | Decision::Resumes { .. }
                | Decision::Unlatched { .. }
                | Decision::Decided { .. }
        )
    });
    same_event
        .filter_map(|(_, d)| match d {
            Decision::Sent { key, press } | Decision::Shared { key, press } => Some((*key, *press)),
            _ => None,
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    /// How often, and how late, the host calls `advance` changes nothing.
    #[test]
    fn the_timer_of_the_host_does_not_matter(
        keymap in keymap(),
        mut typed in typed(),
        ticks in prop::collection::vec(0u64..12_000, 0..40),
    ) {
        // A tick may not come before an event that is told late.
        for (.., odd) in &mut typed {
            if *odd == Odd::Late { *odd = Odd::No }
        }
        let play = |ticks| play(&keymap, &typed, ticks, &mut Notes::default()).0;
        prop_assert_eq!(play(&[]), play(&ticks));
    }

    /// An event told late counts as happening now.
    #[test]
    fn time_does_not_go_back(keymap in keymap(), typed in typed()) {
        let (mut plain, mut late) = (engine(&keymap), engine(&keymap));
        let (mut a, mut b, mut latest) = (Vec::new(), Vec::new(), 0);
        for (at, keyboard, key, press) in events(&typed) {
            latest = at.max(latest);
            plain.0.key(latest, plain.1[keyboard], key, press, &mut a, &mut Silent);
            late.0.key(at, late.1[keyboard], key, press, &mut b, &mut Silent);
        }
        prop_assert_eq!(a, b);
    }

    /// A tap or a `type` action always makes its keys go down, also one that
    /// is held, and leaves what is held as it was.
    #[test]
    fn whatever_is_typed_arrives(keymap in keymap(), typed in typed()) {
        let mut notes = Notes::default();
        play(&keymap, &typed, &[], &mut notes);
        let notes = notes.0;
        let rule = |id| keymap.blocks[0].rule(id).map(|r| &r.action);
        for (at, (_, decision)) in notes.iter().enumerate() {
            let expected = match decision {
                Decision::Matched { rule: id } => match rule(*id) {
                    Some(Action::Type(keys)) => keys.clone(),
                    _ => continue,
                },
                Decision::Decided { rule: id, outcome: Outcome::Tap, .. } => match rule(*id) {
                    Some(Action::TapHold { tap: Some(key), .. }) => vec![*key],
                    _ => continue,
                },
                _ => continue,
            };
            let ours = notes[at + 1..].iter().take_while(|(_, d)| matches!(d,
                Decision::Sent { .. } | Decision::Shared { .. } | Decision::Again { .. }));
            let arrived: Vec<Key> = ours.filter_map(|(_, d)| match d {
                Decision::Sent { key, press: true } => Some(*key),
                Decision::Shared { key, press: true } if key.is_modifier() => Some(*key),
                _ => None,
            }).collect();
            prop_assert_eq!(arrived, expected);
        }
    }

    /// When every key is up, nothing is held and no layer is stuck.
    #[test]
    fn nothing_stays_down(keymap in keymap(), typed in typed()) {
        let (out, mut engine) = play(&keymap, &typed, &[], &mut Notes::default());
        let endless = |r: &Rule| matches!(r.action, Action::Once { timeout: 0, .. });
        let toggles = |r: &Rule| matches!(r.action, Action::Toggle(_));
        let rules = keymap.blocks[0].rules();
        let down = left_down(&out);
        prop_assert!(down.is_ok(), "{:?} twice", down);
        let mut held: Vec<Key> = engine.held().collect();
        held.sort_unstable();
        let mut down = down.unwrap_or_default();
        down.sort_unstable();
        prop_assert_eq!(&held, &down, "the engine knows what the computer sees");
        prop_assert!(held.is_empty() || rules.iter().any(endless));
        prop_assert!(engine.layers_on().count() == 0 || rules.iter().any(toggles));
        // One-shot modifiers without a limit end with the keyboard.
        let mut last = Vec::new();
        for device in [DeviceId(0), DeviceId(1)] {
            engine.detach(0, device, &mut last, &mut Silent);
        }
        prop_assert_eq!(engine.held().count(), 0);
        prop_assert!(engine.at_rest());
    }

    /// A keyboard unplugged in the middle of typing leaves nothing behind.
    #[test]
    fn unplugging_leaves_nothing_behind(keymap in keymap(), typed in typed()) {
        let (mut engine, keyboards) = engine(&keymap);
        let mut out = Vec::new();
        for (at, keyboard, key, press) in events(&typed) {
            if press {
                engine.key(at, keyboards[keyboard], key, press, &mut out, &mut Silent);
            }
        }
        for device in keyboards {
            engine.detach(20_000, device, &mut out, &mut Silent);
        }
        prop_assert_eq!(left_down(&out), Ok(Vec::new()));
        prop_assert!(engine.at_rest());
        let toggles = |r: &Rule| matches!(r.action, Action::Toggle(_));
        prop_assert!(engine.layers_on().count() == 0 || keymap.blocks[0].rules().iter().any(toggles));
    }

    /// Unplugging the keyboard of an undecided key lets the others go on at once.
    #[test]
    fn unplugging_leaves_nobody_waiting(keymap in keymap(), typed in typed(), last in 0u64..5) {
        let (mut engine, keyboards) = engine(&keymap);
        let mut notes = Notes::default();
        let (mut out, mut now) = (Vec::new(), 0);
        for (at, keyboard, key, press) in events(&typed) {
            engine.key(at, keyboards[keyboard], key, press, &mut out, &mut notes);
            now = at.max(now);
        }
        // Two keys at once: the second may wait for the first.
        engine.key(now, keyboards[0], Key(0), true, &mut out, &mut notes);
        engine.key(now + last, keyboards[1], Key(1), true, &mut out, &mut notes);
        engine.detach(now + last, keyboards[0], &mut out, &mut notes);
        let pressed = |d: &Decision| matches!(d, Decision::Input { key: Key(1), press: true });
        let handled = notes.0.iter().rev().find(|(d, n)| *d == keyboards[1] && pressed(n));
        prop_assert!(handled.is_some());
        engine.key(now + last, keyboards[1], Key(1), false, &mut out, &mut notes);
        engine.detach(now + last, keyboards[1], &mut out, &mut notes);
        prop_assert!(engine.at_rest());
        prop_assert_eq!(left_down(&out), Ok(Vec::new()));
    }

    /// A release ends what its press began, in reverse, and does nothing else,
    /// whatever the layers are by then.
    #[test]
    fn a_release_only_ends_what_its_press_began(keymap in keymap(), typed in typed()) {
        let mut notes = Notes::default();
        play(&keymap, &typed, &[], &mut notes);
        let notes = notes.0;
        let mut pressed: Vec<(DeviceId, Key, Vec<Key>)> = Vec::new();
        for (at, (device, decision)) in notes.iter().enumerate() {
            let rest = &notes[at + 1..];
            match decision {
                Decision::Input { key, press: true } => {
                    if matches!(rest.first(), Some((_, Decision::Repeat { .. }))) { continue }
                    pressed.retain(|(d, k, _)| (d, k) != (device, key));
                    let unlatched = |d: &Decision| matches!(d, Decision::Unlatched { .. });
                    if rest.iter().take_while(|(_, d)| !matches!(d, Decision::Input { .. })).any(|(_, d)| unlatched(d)) { continue }
                    let still_down = sent(rest).into_iter().filter(|(_, p)| *p).map(|(k, _)| k);
                    pressed.push((*device, *key, still_down.collect()));
                }
                Decision::ReleasedAsPressed { key, rule } => {
                    let action = rule.and_then(|r| keymap.blocks[0].rule(r)).map(|r| &r.action);
                    let nothing = match action {
                        None | Some(Action::Keys(_)) => false,
                        Some(Action::Type(_) | Action::Toggle(_) | Action::Layer(_)) => true,
                        Some(_) => continue,
                    };
                    let ended = sent(rest);
                    if nothing {
                        prop_assert_eq!(ended, vec![]);
                    } else if let Some((.., keys)) = pressed.iter().find(|(d, k, _)| (d, k) == (device, key)) {
                        let expected: Vec<_> = keys.iter().rev().map(|k| (*k, false)).collect();
                        prop_assert_eq!(ended, expected);
                    }
                }
                _ => {}
            }
        }
    }
}
