//! Blocks of rules that only apply under a condition.

use std::rc::Rc;

use keyrx_engine::Term;
use rhai::{Array, Engine, NativeCallContext};

use crate::api::{a, call, Shared};
use crate::extras::texts;
use crate::limits::CONDITIONS;
use crate::names;
use crate::place::At;
use crate::state::{Refused, State};

pub fn register(engine: &mut Engine, state: &Shared) {
    for (name, is) in [("when_start", true), ("when_not_start", false)] {
        let s = Rc::clone(state);
        engine.register_fn(name, move |ctx: NativeCallContext, text: &str| {
            call(&s, &ctx, |state, at| {
                state.start_block(name, vec![names::condition(text, is)?], at)
            })
        });
    }
    let s = Rc::clone(state);
    engine.register_fn("when_start", move |ctx: NativeCallContext, all: Array| {
        call(&s, &ctx, |state, at| {
            state.start_block("when_start", several(&all)?, at)
        })
    });
    let s = Rc::clone(state);
    engine.register_fn(
        "when_device_start",
        move |ctx: NativeCallContext, pattern: &str| {
            call(&s, &ctx, |state, at| {
                if pattern.is_empty() {
                    let text = "when_device_start() needs a name, such as \"*numpad*\"";
                    return Err(Refused::Call(text.into()));
                }
                let term = Term::Device(names::name(pattern)?.to_owned());
                state.start_block("when_device_start", vec![term], at)
            })
        },
    );
    let s = Rc::clone(state);
    engine.register_fn(
        "when_app_start",
        move |ctx: NativeCallContext, app: &str| {
            call(&s, &ctx, |state, at| when_app(state, at, &[app.to_owned()]))
        },
    );
    let s = Rc::clone(state);
    engine.register_fn(
        "when_app_start",
        move |ctx: NativeCallContext, all: Array| {
            call(&s, &ctx, |state, at| {
                when_app(state, at, &texts("when_app_start", &all)?)
            })
        },
    );
}

fn several(all: &Array) -> Result<Vec<Term>, Refused> {
    let mut terms = Vec::new();
    for one in all {
        let text = one.clone().into_immutable_string().map_err(|kind| {
            format!(
                "when_start([...]) takes conditions in quotes, not {}",
                a(kind)
            )
        })?;
        let term = names::condition(&text, true)?;
        let app = |t: &Term| matches!(t, Term::App(..));
        if !terms.contains(&term) {
            if app(&term) && terms.iter().any(app) {
                let text = "when_start([...]) asks for all of its conditions at once; for one of \
                            several applications write when_app_start([\"code*\", \"firefox*\"])";
                return Err(Refused::Call(text.into()));
            }
            terms.push(term);
        }
    }
    if terms.len() > CONDITIONS {
        return Err(Refused::Call(format!(
            "a block may ask for up to {CONDITIONS} conditions, not {}",
            terms.len()
        )));
    }
    Ok(terms)
}

/// `["code*", "!*private*"]`: one of those without `!`, none of those with it.
fn when_app(state: &mut State, at: At, all: &[String]) -> Result<(), Refused> {
    if all.is_empty() || all.len() > CONDITIONS {
        let text = format!(
            "when_app_start() takes 1 to {CONDITIONS} applications, not {}",
            all.len()
        );
        return Err(text.into());
    }
    let (mut wanted, mut others) = (Vec::new(), Vec::new());
    for name in all {
        match name.strip_prefix('!') {
            Some(name) => others.push(names::app(name)?.to_owned()),
            None => wanted.push(names::app(name)?.to_owned()),
        }
    }
    let terms = [(wanted, true), (others, false)].into_iter();
    let terms = terms.filter(|(names, _)| !names.is_empty());
    let terms = terms.map(|(names, is)| Term::App(names, is)).collect();
    state.start_block("when_app_start", terms, at)
}
