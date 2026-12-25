//! `print` and `debug` write into the notes of the profile.

use std::cell::Cell;
use std::rc::Rc;

use rhai::{Array, Dynamic, Engine, ImmutableString, Map, NativeCallContext};

use crate::api::Shared;
use crate::place::At;

/// Rhai tells the printer a text without its place, so every kind of value has
/// a `print` here that keeps the place first.
pub fn printing(engine: &mut Engine, state: &Shared) {
    let place: Rc<Cell<Option<At>>> = Rc::default();
    let (s, seen) = (state.clone(), Rc::clone(&place));
    let keep = move |ctx: &NativeCallContext| seen.set(Some(s.at(ctx.call_position())));
    let k = keep.clone();
    engine.register_fn("print", move |ctx: NativeCallContext| {
        k(&ctx);
        ImmutableString::new()
    });
    let k = keep.clone();
    engine.register_fn(
        "print",
        move |ctx: NativeCallContext, t: ImmutableString| {
            k(&ctx);
            t
        },
    );
    macro_rules! print {
        ($($kind:ty),*) => {$(
            let k = keep.clone();
            engine.register_fn("print", move |ctx: NativeCallContext, value: $kind| {
                k(&ctx);
                ctx.call_native_fn::<ImmutableString>("to_string", (value,))
            });
        )*};
    }
    print!(char, bool, (), f64, Array, Map, Dynamic);
    let s = state.clone();
    engine.on_print(move |text| {
        let at = place.take().unwrap_or(At::NOWHERE);
        s.borrow_mut().print(at, text);
    });
    let s = state.clone();
    engine.on_debug(move |text, _, position| {
        let at = s.at(position);
        s.borrow_mut().print(at, text);
    });
}
