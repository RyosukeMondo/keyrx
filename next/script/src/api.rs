//! The functions a script can call.

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

use keyrx_engine::{Action, Hold, Key, Micros, Typing, NEVER, USUAL_LIMIT};
use rhai::{Array, Dynamic, Engine, EvalAltResult, NativeCallContext, Position};

use crate::bounded;
use crate::conditions;
use crate::errors::Fatal;
use crate::exact;
use crate::extras::{self, Options};
use crate::lines::Lines;
use crate::names::{self, Target};
use crate::place::At;
use crate::printing::printing;
use crate::state::{Refused, State};

pub type Answer<T = ()> = Result<T, Box<EvalAltResult>>;

/// Milliseconds for `hold_only` without a time.
const HOLD_ONLY_MS: i64 = 200;
/// Keys one press can type.
const MOST_TYPED: usize = 8;

/// Keys pressed together, made by `with_shift` and its like.
#[derive(Clone, Debug)]
pub struct Together(pub Vec<Key>);

/// What the functions of one engine share.
#[derive(Clone)]
pub struct Shared {
    /// What the script said so far, in all its files.
    state: Rc<RefCell<State>>,
    /// The files this engine runs.
    pub lines: Rc<RefCell<Lines>>,
}

impl Shared {
    pub fn new(state: State) -> Self {
        Self {
            state: Rc::new(RefCell::new(state)),
            lines: Rc::default(),
        }
    }

    /// For another engine that adds to the same script.
    pub fn for_another(&self) -> Self {
        Self {
            state: Rc::clone(&self.state),
            lines: Rc::default(),
        }
    }

    pub fn borrow(&self) -> Ref<'_, State> {
        self.state.borrow()
    }

    pub fn borrow_mut(&self) -> RefMut<'_, State> {
        self.state.borrow_mut()
    }

    /// File and line of `position`.
    pub fn at(&self, position: Position) -> At {
        self.lines.borrow().at(position)
    }
}

/// Gives the refusal to Rhai: as an error a script can `try`, or as the end.
pub fn refuse(state: &Shared, ctx: &NativeCallContext, refused: Refused) -> Box<EvalAltResult> {
    let position = ctx.call_position();
    match refused {
        Refused::Call(message) => EvalAltResult::ErrorRuntime(message.into(), position).into(),
        Refused::Script(message, place) => {
            let here = state.at(position);
            let place = Some(state.borrow().place(place.unwrap_or(here)));
            let fatal = Fatal { message, place };
            EvalAltResult::ErrorTerminated(Dynamic::from(fatal), position).into()
        }
    }
}

/// Runs `f` with what the script said so far and the place of this call.
pub fn call(
    state: &Shared,
    ctx: &NativeCallContext,
    f: impl FnOnce(&mut State, At) -> Result<(), Refused>,
) -> Answer {
    let at = state.at(ctx.call_position());
    let result = f(&mut state.borrow_mut(), at);
    result.map_err(|refused| refuse(state, ctx, refused))
}

/// Every function except `load`.
pub fn register(engine: &mut Engine, state: &Shared) {
    blocks(engine, state);
    conditions::register(engine, state);
    simple_rules(engine, state);
    held_rules(engine, state);
    extras::register(engine, state);
    exact::register(engine, state);
    together(engine);
    not_here(engine);
    bounded::register(engine);
    printing(engine, state);
}

fn blocks(engine: &mut Engine, state: &Shared) {
    let s = state.clone();
    engine.register_fn(
        "device_start",
        move |ctx: NativeCallContext, pattern: &str| {
            call(&s, &ctx, |state, at| state.start_device(pattern, at))
        },
    );
    let s = state.clone();
    engine.register_fn("device_end", move |ctx: NativeCallContext| {
        call(&s, &ctx, State::end_device)
    });
    for name in [
        "when_end",
        "when_not_end",
        "when_device_end",
        "when_app_end",
    ] {
        let s = state.clone();
        engine.register_fn(name, move |ctx: NativeCallContext| {
            call(&s, &ctx, |state, _| state.end_block(name))
        });
    }
}

/// "a number" for Rhai's name of a type.
pub fn a(kind: &str) -> &str {
    match kind {
        "i64" => "a number",
        "f64" => "a number with a point",
        "array" => "a list",
        "bool" => "true or false",
        "()" => "nothing",
        "map" => "an object map",
        "char" => "a single character",
        "Fn" => "a function",
        k if k.contains("tring") || k.contains("str") => "a text",
        k if k.contains("ModifiedKey") => "a combination",
        _ => "something else",
    }
}

fn simple_rules(engine: &mut Engine, state: &Shared) {
    let s = state.clone();
    engine.register_fn("map", move |ctx: NativeCallContext, key: &str, to: &str| {
        call(&s, &ctx, |state, at| {
            state.rule("map", names::pressed(key)?, does(to)?, at)
        })
    });
    let s = state.clone();
    engine.register_fn(
        "map",
        move |ctx: NativeCallContext, key: &str, to: Together| {
            call(&s, &ctx, |state, at| {
                state.rule("map", names::pressed(key)?, Action::Keys(to.0), at)
            })
        },
    );
    let s = state.clone();
    engine.register_fn(
        "sequence",
        move |ctx: NativeCallContext, key: &str, keys: Array| {
            call(&s, &ctx, |state, at| {
                let key = names::pressed(key)?;
                state.rule("sequence", key, Action::Type(typed(&keys)?), at)
            })
        },
    );
    let s = state.clone();
    engine.register_fn(
        "one_shot",
        move |ctx: NativeCallContext, k: &str, m: &str| {
            call(&s, &ctx, |state, at| {
                one_shot(state, at, k, m, 0, USUAL_LIMIT)
            })
        },
    );
    let s = state.clone();
    engine.register_fn(
        "one_shot",
        move |ctx: NativeCallContext, k: &str, m: &str, ms: i64| {
            call(&s, &ctx, |state, at| {
                one_shot(state, at, k, m, ms, USUAL_LIMIT)
            })
        },
    );
}

/// What `to` is for a key that is mapped to it.
pub fn does(to: &str) -> Result<Action, String> {
    Ok(match names::target(to)? {
        Target::Key(to) => Action::Keys(vec![to]),
        Target::Layer(id) => Action::Layer(id),
        Target::Lock(id) => Action::Toggle(id),
    })
}

fn typed(keys: &Array) -> Result<Vec<Key>, Refused> {
    if keys.is_empty() || keys.len() > MOST_TYPED {
        return Err(Refused::Call(format!(
            "sequence() types 1 to {MOST_TYPED} keys, not {}",
            keys.len()
        )));
    }
    let read = |one: &Dynamic| {
        let text = one.clone().into_immutable_string().map_err(|kind| {
            format!("sequence() takes a list of keys in quotes, not {}", a(kind))
        })?;
        names::sent(&text)
    };
    Ok(keys.iter().map(read).collect::<Result<_, String>>()?)
}

/// `limit`: held as long as this, it is an ordinary modifier.
pub fn one_shot(
    state: &mut State,
    at: At,
    key: &str,
    modifier: &str,
    ms: i64,
    limit: Micros,
) -> Result<(), Refused> {
    let key = names::pressed(key)?;
    let modifier = names::sent(modifier)?;
    if !modifier.is_modifier() {
        return Err(Refused::Call(format!(
            "one_shot() works with Shift, Ctrl, Alt and Meta, such as \"VK_LShift\", not with {}",
            modifier.name().unwrap_or_default()
        )));
    }
    let timeout = match ms {
        0 => 0,
        ms => millis("one_shot", ms)?,
    };
    let action = Action::Once {
        modifier,
        timeout,
        limit,
    };
    state.rule("one_shot", key, action, at)
}

/// Milliseconds as the engine counts.
pub fn millis(func: &str, ms: i64) -> Result<u64, Refused> {
    match u16::try_from(ms) {
        Ok(ms) if ms > 0 => Ok(u64::from(ms) * 1000),
        _ => {
            let least = if func == "one_shot" {
                "0 (no limit)"
            } else {
                "1"
            };
            Err(Refused::Call(format!(
                "the time of {func}() is in milliseconds, {least} to 65535, not {ms}"
            )))
        }
    }
}

fn held(func: &str, text: &str) -> Result<Hold, Refused> {
    match names::target(text)? {
        Target::Key(key) => Ok(Hold::Key(key)),
        Target::Layer(id) => Ok(Hold::Layer(id)),
        Target::Lock(_) => Err(Refused::Call(format!(
            "{func}() can hold a key (\"VK_LCtrl\") or a layer (\"MD_00\"), not the lock \
             \"{text}\"; use map() for a lock"
        ))),
    }
}

fn held_rules(engine: &mut Engine, state: &Shared) {
    for (name, typing) in [
        ("tap_hold", Typing::Decides),
        ("tap_hold_timeout_only", Typing::Ignored),
    ] {
        let s = state.clone();
        engine.register_fn(
            name,
            move |ctx: NativeCallContext, key: &str, tap: &str, hold: &str, ms: i64| {
                call(&s, &ctx, |state, at| {
                    let options = Options { typing, pause: 0 };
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
        "hold_only",
        move |ctx: NativeCallContext, k: &str, h: &str| {
            call(&s, &ctx, |state, at| {
                hold_only(state, at, k, h, HOLD_ONLY_MS)
            })
        },
    );
    let s = state.clone();
    engine.register_fn(
        "hold_only",
        move |ctx: NativeCallContext, k: &str, h: &str, ms: i64| {
            call(&s, &ctx, |state, at| hold_only(state, at, k, h, ms))
        },
    );
}

/// `[key, hold]` as in the script; `ms`: `None` if no time makes it a hold.
pub fn tap_hold(
    state: &mut State,
    at: At,
    name: &str,
    [key, layer]: [&str; 2],
    tap: Vec<Key>,
    ms: Option<i64>,
    Options { typing, pause }: Options,
) -> Result<(), Refused> {
    let key = names::pressed(key)?;
    let hold = held(name, layer)?;
    if typing == Typing::Ignored && matches!(hold, Hold::Layer(_)) {
        return Err(Refused::Call(format!(
            "{name}() can only hold a key such as \"VK_LCtrl\", not the layer \"{layer}\"; use \
             tap_hold() for a layer"
        )));
    }
    let action = Action::TapHold {
        tap,
        hold,
        limit: ms.map_or(Ok(NEVER), |ms| millis(name, ms))?,
        typing,
        pause,
    };
    state.rule(name, key, action, at)
}

fn hold_only(state: &mut State, at: At, key: &str, hold: &str, ms: i64) -> Result<(), Refused> {
    let key = names::pressed(key)?;
    let action = Action::TapHold {
        tap: Vec::new(),
        hold: held("hold_only", hold)?,
        limit: millis("hold_only", ms)?,
        typing: Typing::Decides,
        pause: 0,
    };
    state.rule("hold_only", key, action, at)
}

fn combination(key: &str, [shift, ctrl, alt, win]: [bool; 4]) -> Answer<Together> {
    let key = names::sent(key).map_err(Box::<EvalAltResult>::from)?;
    let modifiers = [
        (shift, "LShift"),
        (ctrl, "LCtrl"),
        (alt, "LAlt"),
        (win, "LMeta"),
    ];
    let wanted = modifiers.into_iter().filter(|(on, _)| *on);
    let mut keys: Vec<Key> = wanted.filter_map(|(_, m)| Key::from_name(m)).collect();
    if !keys.contains(&key) {
        keys.push(key);
    }
    Ok(Together(keys))
}

fn together(engine: &mut Engine) {
    // `type_of` has always given this name.
    engine.register_type_with_name::<Together>(
        "keyrx_compiler::parser::functions::modifiers::ModifiedKey",
    );
    for (name, with) in [
        ("with_shift", [true, false, false, false]),
        ("with_ctrl", [false, true, false, false]),
        ("with_alt", [false, false, true, false]),
        ("with_win", [false, false, false, true]),
    ] {
        engine.register_fn(name, move |key: &str| combination(key, with));
    }
    engine.register_fn(
        "with_mods",
        |key: &str, shift: bool, ctrl: bool, alt: bool, win: bool| {
            combination(key, [shift, ctrl, alt, win])
        },
    );
}

/// Rhai has a clock; a profile must not depend on it.
fn not_here(engine: &mut Engine) {
    fn no_time() -> Answer {
        Err("a script cannot use the time: it must give the same profile whenever it runs".into())
    }
    engine.register_fn("timestamp", no_time);
    engine.register_fn("sleep", |_: i64| no_time());
    engine.register_fn("sleep", |_: f64| no_time());
}
