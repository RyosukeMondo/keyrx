//! What a key means is settled by what was down when it was pressed, however
//! late it is decided: checked against a model that knows only the order of
//! presses and releases and which tap-hold keys became a hold; that rolling
//! over two layer keys types the first, it knows by itself.
#![allow(clippy::indexing_slicing, clippy::expect_used)]

use std::sync::Arc;

use keyrx_engine::{
    Action, Block, Decision, DeviceId, Emit, Engine, Hand, Hold, Key, Keymap, LayerId, Micros,
    Outcome, Rule, Term, Typing, Why, NEVER,
};
use proptest::prelude::*;

const SHIFTS: [Key; 2] = [Key(0x100), Key(0x101)];
/// Letters without a rule of their own, then tap-hold keys.
const PLAIN: u16 = 4;
const ALL: u16 = 8;
/// What a letter types on the layer.
const ON_LAYER: u16 = 0x230;
/// A one-shot key and its modifier.
const ONCE: Key = Key(ALL);
const ALT: Key = Key(0x105);
const KEYBOARDS: u16 = 2;

/// What a tap-hold key does, its limit, how typing decides, and the
/// pause it needs.
type Setting = (Hold, Micros, Typing, Micros);

fn setting() -> impl Strategy<Value = Setting> {
    let hold = prop_oneof![
        Just(Hold::Layer(LayerId(0))),
        (0x102u16..0x105).prop_map(|k| Hold::Key(Key(k))),
    ];
    let typing = prop_oneof![
        Just(Typing::Decides),
        Just(Typing::AtOnce),
        Just(Typing::Ignored),
        Just(Typing::OtherHand),
    ];
    let pause = prop_oneof![Just(0), 0u64..200];
    let limit = prop_oneof![5 => 1u64..300, 1 => Just(NEVER)];
    (hold, limit, typing, pause)
}

fn keymap(settings: &[Setting], (timeout, limit): (Micros, Micros)) -> Arc<Keymap> {
    let rule = |key, when, action| Rule {
        key: Key(key),
        with: Vec::new(),
        when,
        action,
        line: 0,
    };
    let on = || vec![Term::Layer(LayerId(0), true)];
    let plain = (0..PLAIN).map(|k| rule(k, on(), Action::Keys(vec![Key(ON_LAYER + k)])));
    let holds = (PLAIN..)
        .zip(settings)
        .map(|(key, &(hold, limit, typing, pause))| {
            let tap = vec![Key(key)];
            let action = Action::TapHold {
                tap,
                hold,
                limit,
                typing,
                pause,
            };
            rule(key, Vec::new(), action)
        });
    let once = Action::Once {
        modifier: ALT,
        timeout,
        limit,
    };
    let once = [rule(ONCE.0, Vec::new(), once)];
    let rules = plain.chain(holds).chain(once).collect();
    // Every second key is of the right hand.
    let right = (0..ALL).filter(|k| k % 2 == 1);
    let hands = right.map(|k| (Key(k), Hand::Right)).collect();
    Arc::new(Keymap {
        blocks: vec![Block::new("*".into(), rules).with_hands(hands)],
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
        1 => Just(ONCE),
    ];
    prop::collection::vec((0u64..150, 0..KEYBOARDS, key), 0..40).prop_map(|presses| {
        let (mut now, mut down, mut all) = (0, Vec::new(), Vec::new());
        for (wait, keyboard, key) in presses {
            now += wait;
            // One output is not sent twice, so a letter is down only once.
            let same = |d: &&(u16, Key)| d.1 == key && key.0 < PLAIN;
            let keyboard = down.iter().find(same).map_or(keyboard, |d| d.0);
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

/// What became of a tap-hold key, and whether because of what was typed before.
type Decided = (Outcome, bool);

/// What was sent, and the outcome of each tap-hold press in order.
fn play(keymap: &Arc<Keymap>, typing: &[Typed]) -> (Vec<Emit>, Vec<Decided>) {
    let mut engine = Engine::new(Arc::clone(keymap));
    for _ in 0..KEYBOARDS {
        engine.attach(vec!["k".into()]);
    }
    let (mut out, mut outcomes) = (Vec::new(), Vec::new());
    let mut note = |_: Micros, _: DeviceId, decision: Decision| {
        if let Decision::Decided { outcome, why, .. } = decision {
            outcomes.push((outcome, matches!(why, Why::JustTyped { .. })));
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

/// The model: what is down and what is latched, in the order it was typed.
struct Model<'a> {
    settings: &'a [Setting],
    timeout: Micros,
    /// From when on a one-shot key counts as held.
    limit: Micros,
    down: Vec<(Typed, Option<Hold>)>,
    /// The one-shot key of each keyboard.
    once: Vec<Once>,
    letters: Vec<(Key, Vec<Key>)>,
    /// When the last letter was pressed.
    typed_at: Option<Micros>,
    /// The last key pressed, if it became a hold.
    last: Option<Last>,
}

/// A key that became a hold, what there was when it was pressed, and what was
/// released since.
struct Last {
    key: Typed,
    hold: Option<Hold>,
    down: Vec<(Typed, Option<Hold>)>,
    once: Vec<Once>,
    since: Vec<Typed>,
}

/// Whether both are of one key.
fn same(a: &Typed, b: &Typed) -> bool {
    (a.keyboard, a.key) == (b.keyboard, b.key)
}

/// The one-shot key.
#[derive(Clone, Copy, PartialEq)]
enum Once {
    Off,
    /// Down since then. `spent`: it leaves nothing latched, because something
    /// was typed or it was latched already.
    Down {
        since: Micros,
        spent: bool,
    },
    /// Tapped: for a key pressed before this time.
    Latched(Micros),
}

impl Once {
    /// Whether a key pressed at `at` gets the modifier.
    fn applies(self, at: Micros) -> bool {
        match self {
            Self::Off => false,
            Self::Down { .. } => true,
            Self::Latched(until) => at < until,
        }
    }
}

impl Model<'_> {
    /// The limit of a key that switches a layer and is a hold at once.
    fn at_once(&self, key: Key) -> Option<Micros> {
        let at = usize::from(key.0.checked_sub(PLAIN)?);
        match self.settings.get(at)? {
            (Hold::Layer(_), limit, Typing::AtOnce, _) => Some(*limit),
            _ => None,
        }
    }

    /// `event` releases a key: if it is held for a layer and the last key too,
    /// which waited until now, it types, and everything is for it as it was when
    /// the last key was pressed.
    fn roll(&mut self, event: &Typed) {
        let Some(last) = self.last.take() else {
            return;
        };
        let held = |d: &(Typed, Option<Hold>)| same(&d.0, event) && d.1.is_some();
        let waited = (self.at_once(last.key.key))
            .is_some_and(|limit| event.at < last.key.at.saturating_add(limit));
        let rolls = waited && !same(&last.key, event) && last.down.iter().any(held);
        if !rolls || self.at_once(event.key).is_none() {
            // Another release: the last key can still wait.
            if !same(&last.key, event) {
                let mut last = last;
                last.since.push(*event);
                self.last = Some(last);
            }
            return;
        }
        (self.down, self.once) = (last.down, last.once);
        self.letter(last.key.at, event.key);
        self.down.push((last.key, last.hold));
        for event in &last.since {
            self.release(event);
        }
    }

    fn release(&mut self, event: &Typed) {
        if event.key == ONCE {
            self.once_key(event);
        } else {
            self.down.retain(|(d, _)| !same(d, event));
        }
    }

    fn once_key(&mut self, event: &Typed) {
        let (timeout, limit) = (self.timeout, self.limit);
        let Some(once) = self.once.get_mut(usize::from(event.keyboard)) else {
            return;
        };
        let latched = matches!(once, Once::Latched(_)) && once.applies(event.at);
        *once = match (event.press, *once) {
            (true, _) => Once::Down {
                since: event.at,
                spent: latched,
            },
            (false, Once::Down { since, spent }) if !spent && event.at < since + limit => {
                let endless = timeout == 0;
                Once::Latched(if endless {
                    Micros::MAX
                } else {
                    event.at + timeout
                })
            }
            (false, _) => Once::Off,
        };
    }

    /// A letter was typed by the key pressed at `at`.
    fn letter(&mut self, at: Micros, key: Key) {
        let holds = self.down.iter().filter_map(|(_, hold)| *hold);
        let modifier = |hold| match hold {
            Hold::Key(key) => Some(key),
            Hold::Layer(_) => None,
        };
        let mut modifiers: Vec<Key> = holds.clone().filter_map(modifier).collect();
        modifiers.extend(self.once.iter().any(|o| o.applies(at)).then_some(ALT));
        modifiers.sort_unstable();
        modifiers.dedup();
        let layer = holds.into_iter().any(|h| matches!(h, Hold::Layer(_)));
        let key = if layer && key.0 < PLAIN {
            Key(ON_LAYER + key.0)
        } else {
            key
        };
        self.letters.push((key, modifiers));
        self.typed_at = Some(at);
        for once in &mut self.once {
            *once = match once {
                Once::Down { since, .. } => Once::Down {
                    since: *since,
                    spent: true,
                },
                _ => Once::Off,
            };
        }
    }
}

/// What should be sent, from the order of the events and the outcomes alone.
fn expected(
    settings: &[Setting],
    (timeout, limit): (Micros, Micros),
    typing: &[Typed],
    outcomes: &[Decided],
) -> Vec<(Key, Vec<Key>)> {
    let mut outcomes = outcomes.iter();
    let mut model = Model {
        settings,
        timeout,
        limit,
        down: Vec::new(),
        once: vec![Once::Off; usize::from(KEYBOARDS)],
        letters: Vec::new(),
        typed_at: None,
        last: None,
    };
    for event in typing {
        if event.press {
            model.last = None;
        } else {
            model.roll(event);
            model.release(event);
            continue;
        }
        if event.key == ONCE {
            model.once_key(event);
        } else {
            let setting = event.key.0.checked_sub(PLAIN).map(usize::from);
            let setting = setting.and_then(|at| model.settings.get(at));
            let hold = match setting {
                _ if event.key.is_modifier() => Some(Hold::Key(event.key)),
                Some(&(hold, .., pause)) => {
                    let decided = outcomes.next();
                    let &(outcome, soon) = decided.expect("each tap-hold press is decided");
                    let ago = model.typed_at.map(|at| event.at - at);
                    assert_eq!(soon, ago.is_some_and(|ago| ago < pause), "{event:?}");
                    (outcome == Outcome::Hold).then_some(hold)
                }
                None => None,
            };
            if hold.is_none() {
                model.letter(event.at, event.key);
            } else {
                model.last = Some(Last {
                    key: *event,
                    hold,
                    down: model.down.clone(),
                    once: model.once.clone(),
                    since: Vec::new(),
                });
            }
            model.down.push((*event, hold));
        }
    }
    model.letters
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6000))]

    /// The modifiers on a typed key, and the layer it is typed on, are those
    /// that were down when it was pressed, on whichever keyboard; so with a
    /// tapped one-shot modifier. Held or tapped twice, a one-shot key is an
    /// ordinary modifier. A tap-hold key that needs a pause is a tap at once
    /// exactly if it had none.
    #[test]
    fn a_key_means_what_it_meant_when_it_was_pressed(
        settings in prop::collection::vec(setting(), usize::from(ALL - PLAIN)),
        once in (0u64..200, 0u64..200),
        typing in typing(),
    ) {
        let (sent, outcomes) = play(&keymap(&settings, once), &typing);
        prop_assert_eq!(letters(&sent), expected(&settings, once, &typing, &outcomes));
    }
}
