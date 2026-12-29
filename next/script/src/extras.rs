//! Functions for what the old engine could not do. Each is named after the
//! setting of the settings file that does the same.

use keyrx_config::{closest, MOST_KEYS};
use keyrx_engine::{Hand, Key, Micros, Typing};
use rhai::{Array, Dynamic, Engine, Map, NativeCallContext};

use crate::api::{a, call, does, millis, one_shot, tap_hold, Shared, Together};
use crate::names;
use crate::place::At;
use crate::state::{Refused, State};

/// What the object map after the time of a tap-hold function says.
#[derive(Clone, Copy)]
pub struct Options {
    pub typing: Typing,
    pub pause: Micros,
}

pub fn register(engine: &mut Engine, state: &Shared) {
    options(engine, state);
    chords(engine, state);
    keyboard(engine, state);
}

fn options(engine: &mut Engine, state: &Shared) {
    for (name, typing) in [
        ("tap_hold", Typing::Decides),
        ("tap_hold_timeout_only", Typing::Ignored),
    ] {
        let s = state.clone();
        engine.register_fn(
            name,
            move |ctx: NativeCallContext, key: &str, tap: &str, hold: &str, ms: i64, more: Map| {
                call(&s, &ctx, |state, at| {
                    let options = tap_hold_options(name, &more, typing)?;
                    tap_hold(
                        state,
                        at,
                        name,
                        [key, hold],
                        vec![names::sent(tap)?],
                        Some(ms),
                        options,
                    )
                })
            },
        );
    }
    let s = state.clone();
    engine.register_fn(
        "one_shot",
        move |ctx: NativeCallContext, k: &str, m: &str, ms: i64, more: Map| {
            call(&s, &ctx, |state, at| {
                known("one_shot", &more, &["after"])?;
                let limit = time("one_shot", &more, "after")?;
                let limit = limit.unwrap_or(keyrx_engine::USUAL_LIMIT);
                one_shot(state, at, k, m, ms, limit)
            })
        },
    );
}

pub fn tap_hold_options(func: &str, more: &Map, usual: Typing) -> Result<Options, Refused> {
    let ways = [
        ("other_hand", Typing::OtherHand),
        ("at_once", Typing::AtOnce),
    ];
    let mut typing = usual;
    if usual == Typing::Ignored {
        known(func, more, &["pause"])?;
    } else {
        known(func, more, &["other_hand", "at_once", "pause"])?;
        for (name, way) in ways {
            if flag(func, more, name)? {
                if typing != usual {
                    let text = "\"other_hand\" and \"at_once\" are two answers to one question; \
                                remove one of the two";
                    return Err(Refused::Call(text.into()));
                }
                typing = way;
            }
        }
    }
    let pause = time(func, more, "pause")?.unwrap_or(0);
    Ok(Options { typing, pause })
}

fn flag(func: &str, more: &Map, name: &str) -> Result<bool, Refused> {
    let given = more.get(name).map(Dynamic::as_bool).transpose();
    let given = given
        .map_err(|kind| format!("\"{name}\" of {func}() is true or false, not {}", a(kind)))?;
    Ok(given == Some(true))
}

/// Refuses a name in `more` that is not in `names`.
fn known(func: &str, more: &Map, names: &[&str]) -> Result<(), Refused> {
    let Some(wrong) = more.keys().find(|k| !names.contains(&k.as_str())) else {
        return Ok(());
    };
    let hint = match closest(wrong, names.iter().copied()) {
        Some(near) => format!("did you mean \"{near}\"?"),
        None => format!("it can have {}", names.join(" and ")),
    };
    let wrong = names::short(wrong);
    Err(format!("{func}() has no option \"{wrong}\"; {hint}").into())
}

/// Milliseconds from 0 on.
fn time(func: &str, more: &Map, name: &str) -> Result<Option<Micros>, Refused> {
    let Some(value) = more.get(name) else {
        return Ok(None);
    };
    let ms = value.as_int().ok().and_then(|ms| u16::try_from(ms).ok());
    match ms {
        Some(ms) => Ok(Some(Micros::from(ms) * 1000)),
        None => Err(format!("\"{name}\" of {func}() is in milliseconds, 0 to 65535").into()),
    }
}

/// The names in a list.
pub fn texts(func: &str, all: &Array) -> Result<Vec<String>, Refused> {
    let text = |one: &Dynamic| {
        let text = one.clone().into_string();
        text.map_err(|kind| format!("{func}() takes a list of names in quotes, not {}", a(kind)))
    };
    Ok(all.iter().map(text).collect::<Result<_, String>>()?)
}

fn chords(engine: &mut Engine, state: &Shared) {
    let s = state.clone();
    engine.register_fn(
        "chord",
        move |ctx: NativeCallContext, all: Array, to: &str| {
            call(&s, &ctx, |state, at| {
                state.rule_for("chord", together(&all)?, does(to)?, at)
            })
        },
    );
    let s = state.clone();
    engine.register_fn(
        "chord",
        move |ctx: NativeCallContext, all: Array, to: Together| {
            call(&s, &ctx, |state, at| {
                let action = keyrx_engine::Action::Keys(to.0);
                state.rule_for("chord", together(&all)?, action, at)
            })
        },
    );
}

/// The keys of a chord.
pub fn together(all: &Array) -> Result<Vec<Key>, Refused> {
    if all.len() < 2 || all.len() > MOST_KEYS {
        let text = format!("a chord has 2 to {MOST_KEYS} keys, not {}", all.len());
        return Err(text.into());
    }
    let mut keys = Vec::new();
    for name in texts("chord", all)? {
        let key = names::pressed(&name)?;
        if keys.contains(&key) {
            return Err(format!("\"{}\" is twice in this chord", names::short(&name)).into());
        }
        keys.push(key);
    }
    Ok(keys)
}

/// What is true for a whole keyboard.
fn keyboard(engine: &mut Engine, state: &Shared) {
    let s = state.clone();
    engine.register_fn("chord_within", move |ctx: NativeCallContext, ms: i64| {
        call(&s, &ctx, |state, at| {
            let time = millis("chord_within", ms)?;
            if let Some((_, first)) = state.settings("chord_within", at)?.chord_time {
                let first = state.seen_from(first, at);
                return Err(twice("chord_within() was called", &first));
            }
            state.settings("chord_within", at)?.chord_time = Some((time, at));
            Ok(())
        })
    });
    let s = state.clone();
    engine.register_fn(
        "hands",
        move |ctx: NativeCallContext, side: &str, all: Array| {
            call(&s, &ctx, |state, at| hands(state, at, side, &all))
        },
    );
}

fn hands(state: &mut State, at: At, side: &str, all: &Array) -> Result<(), Refused> {
    let hand = match side {
        "left" => Hand::Left,
        "right" => Hand::Right,
        "either" => Hand::Either,
        _ => {
            let side = names::short(side);
            let text = format!("a hand is \"left\", \"right\" or \"either\", not \"{side}\"");
            return Err(text.into());
        }
    };
    for name in texts("hands", all)? {
        let key = names::pressed(&name)?;
        let hands = &mut state.settings("hands", at)?.hands;
        if let Some(&(.., first)) = hands.iter().find(|(k, ..)| *k == key) {
            let first = state.seen_from(first, at);
            return Err(twice(&format!("{name} was given a hand"), &first));
        }
        hands.push((key, hand, at));
    }
    Ok(())
}

pub fn twice(what: &str, first: &str) -> Refused {
    Refused::Call(format!("{what} already ({first}); remove one of the two"))
}
