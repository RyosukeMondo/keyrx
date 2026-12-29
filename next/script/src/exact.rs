//! Functions for layouts in which many keys are tapped quickly: a hold that no
//! time decides, taps of several keys, keys without Shift, exact modifiers.

use keyrx_engine::{Action, Key, Modifier, Typing};
use rhai::{Array, Engine, EvalAltResult, Map, NativeCallContext};

use crate::api::{call, tap_hold, Answer, Shared, Together};
use crate::extras::{tap_hold_options, together, twice};
use crate::names;
use crate::state::Refused;

const TAP_HOLD: &str = "tap_hold";

/// Keys pressed together with every Shift up, made by `without_shift`.
#[derive(Clone, Debug)]
struct Unshifted(Vec<Key>);

/// What is typed by a tap: one key or a combination.
trait Tap: Clone + 'static {
    fn keys(self) -> Result<Vec<Key>, Refused>;
}

impl Tap for rhai::ImmutableString {
    fn keys(self) -> Result<Vec<Key>, Refused> {
        Ok(vec![names::sent(&self)?])
    }
}

impl Tap for Together {
    fn keys(self) -> Result<Vec<Key>, Refused> {
        Ok(self.0)
    }
}

pub fn register(engine: &mut Engine, state: &Shared) {
    without_a_time::<rhai::ImmutableString>(engine, state);
    without_a_time::<Together>(engine, state);
    with_a_time(engine, state);
    unshifted(engine, state);
    let s = state.clone();
    engine.register_fn("exact_modifiers", move |ctx: NativeCallContext| {
        call(&s, &ctx, |state, at| {
            if let Some(first) = state.settings("exact_modifiers", at)?.exact {
                let first = state.seen_from(first, at);
                return Err(twice("exact_modifiers() was called", &first));
            }
            state.settings("exact_modifiers", at)?.exact = Some(at);
            Ok(())
        })
    });
}

/// `tap_hold(key, tap, hold)`: then no time makes it a hold.
fn without_a_time<T: Tap>(engine: &mut Engine, state: &Shared) {
    let s = state.clone();
    engine.register_fn(
        TAP_HOLD,
        move |ctx: NativeCallContext, key: &str, tap: T, hold: &str| {
            rule(&s, &ctx, [key, hold], tap, None, &Map::new())
        },
    );
    let s = state.clone();
    engine.register_fn(
        TAP_HOLD,
        move |ctx: NativeCallContext, key: &str, tap: T, hold: &str, more: Map| {
            rule(&s, &ctx, [key, hold], tap, None, &more)
        },
    );
}

/// The usual form, for a tap of several keys.
fn with_a_time(engine: &mut Engine, state: &Shared) {
    let s = state.clone();
    engine.register_fn(
        TAP_HOLD,
        move |ctx: NativeCallContext, key: &str, tap: Together, hold: &str, ms: i64| {
            rule(&s, &ctx, [key, hold], tap, Some(ms), &Map::new())
        },
    );
    let s = state.clone();
    engine.register_fn(
        TAP_HOLD,
        move |ctx: NativeCallContext, key: &str, tap: Together, hold: &str, ms: i64, more: Map| {
            rule(&s, &ctx, [key, hold], tap, Some(ms), &more)
        },
    );
}

/// `ms`: `None` if no time makes it a hold.
fn rule(
    state: &Shared,
    ctx: &NativeCallContext,
    names: [&str; 2],
    tap: impl Tap,
    ms: Option<i64>,
    more: &Map,
) -> Answer {
    call(state, ctx, |state, at| {
        let options = tap_hold_options(TAP_HOLD, more, Typing::Decides)?;
        tap_hold(state, at, TAP_HOLD, names, tap.keys()?, ms, options)
    })
}

fn unshifted(engine: &mut Engine, state: &Shared) {
    engine.register_type_with_name::<Unshifted>("a combination without Shift");
    engine.register_fn("without_shift", |key: &str| -> Answer<Unshifted> {
        without_shift(vec![names::sent(key).map_err(Box::<EvalAltResult>::from)?])
    });
    engine.register_fn("without_shift", |keys: Together| without_shift(keys.0));
    let s = state.clone();
    engine.register_fn(
        "map",
        move |ctx: NativeCallContext, key: &str, to: Unshifted| {
            call(&s, &ctx, |state, at| {
                state.rule("map", names::pressed(key)?, Action::Unshifted(to.0), at)
            })
        },
    );
    let s = state.clone();
    engine.register_fn(
        "chord",
        move |ctx: NativeCallContext, all: Array, to: Unshifted| {
            call(&s, &ctx, |state, at| {
                state.rule_for("chord", together(&all)?, Action::Unshifted(to.0), at)
            })
        },
    );
}

fn without_shift(keys: Vec<Key>) -> Answer<Unshifted> {
    if keys
        .iter()
        .any(|key| key.modifier() == Some(Modifier::Shift))
    {
        return Err("without_shift() cannot press Shift itself".into());
    }
    Ok(Unshifted(keys))
}
