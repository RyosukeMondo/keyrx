//! A mistake of Rhai 1.23, repaired in 1.27: in `let x = { let a = 1; switch a { ... } };`
//! it leaves out `let a` as if nobody needed it. `a` is then whatever variable
//! stands at its place, or none, which ends the program.
//!
//! Old scripts may have come to depend on it, so nothing is repaired: the
//! script gets a warning, or an error where there is no variable at all. With a
//! Rhai that has it repaired this file can go; `tests/old_scripts.rs` will say so.

use std::cell::Cell;
use std::rc::Rc;

use rhai::{Dynamic, Engine, EvalAltResult, Position};

use crate::errors::Fatal;

/// Looks at every use of a variable whether it gets the one of this name. The
/// first time it does not, `seen` is set, or the script ends if `stop`.
///
/// Another variable of the same name cannot be told from the right one.
pub fn watch(engine: &mut Engine, seen: &Rc<Cell<bool>>, stop: bool) {
    let seen = Rc::clone(seen);
    // Rhai marks it so because it may change with a new version.
    #[allow(deprecated)]
    engine.on_var(move |name, from_top, context| {
        // Without a number Rhai looks for the name.
        let Some(above) = from_top.checked_sub(1) else {
            return Ok(None);
        };
        let there = context.scope().iter_raw().nth(above);
        if there.is_some_and(|(there, ..)| there == name) {
            return Ok(None);
        }
        seen.set(true);
        if there.is_some() && !stop {
            return Ok(None);
        }
        let fatal = Fatal {
            message: message(name, there.is_some()),
            place: None,
        };
        Err(EvalAltResult::ErrorTerminated(Dynamic::from(fatal), Position::NONE).into())
    });
}

fn message(name: &str, another: bool) -> String {
    let does = if another {
        "takes another variable here"
    } else {
        "stops here"
    };
    format!(
        "\"{name}\" does not have its value: Rhai forgets a let that stands in the same {{ }} as \
         the switch or if that gives the result, and {does}; put the let in front of the {{ }}"
    )
}
