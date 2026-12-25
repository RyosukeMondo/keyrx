//! What Rhai reports, as a place and a sentence for a person.

use keyrx_engine::Key;
use rhai::{EvalAltResult, LexError, ParseErrorType, Position};

use crate::api::{a, Shared};
use crate::limits::{CALLS_DEEP, FUNCTIONS, LIST_ENTRIES, MAP_ENTRIES, TEXT_BYTES, VARIABLES};
use crate::names::short;
use crate::place::{Place, Problem};
use crate::usage;

/// Ends a script for good, past any `try`.
#[derive(Clone, Debug)]
pub struct Fatal {
    pub message: String,
    /// `None`: where Rhai says it happened.
    pub place: Option<Place>,
}

/// The error behind the calls that led to it, the nearest place that is known,
/// and whether it is in a function.
pub fn innermost(error: &EvalAltResult) -> (&EvalAltResult, Position, bool) {
    let (mut error, mut around, mut in_function) = (error, Position::NONE, false);
    loop {
        let position = error.position();
        if !position.is_none() {
            around = position;
        }
        match error {
            EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => {
                in_function = true;
                error = inner;
            }
            EvalAltResult::ErrorInModule(_, inner, _) => error = inner,
            _ => return (error, around, in_function),
        }
    }
}

/// What went wrong in the script `file` and whether a `try` may go on after
/// it. `functions` are the names of the script's own.
pub fn explain(
    error: &EvalAltResult,
    state: &Shared,
    file: &str,
    functions: &[String],
) -> (Problem, bool) {
    let (error, position, in_function) = innermost(error);
    let place = if position.is_none() {
        Place {
            file: file.to_owned(),
            line: 0,
        }
    } else {
        state.borrow().place(state.at(position))
    };
    if let EvalAltResult::ErrorTerminated(token, _) = error {
        let fatal = token.clone().try_cast::<Fatal>();
        let (message, at) = fatal.map_or_else(
            || ("the script was stopped".into(), None),
            |fatal| (fatal.message, fatal.place),
        );
        let place = at.unwrap_or(place);
        return (Problem { place, message }, true);
    }
    let message = sentence(error, functions, in_function);
    let fatal = !error.is_catchable() && !matches!(error, EvalAltResult::ErrorParsing(..));
    (Problem { place, message }, fatal)
}

fn sentence(error: &EvalAltResult, functions: &[String], in_function: bool) -> String {
    use EvalAltResult as E;
    match error {
        E::ErrorParsing(kind, _) => grammar(kind),
        E::ErrorFunctionNotFound(signature, _) => usage::explain(signature, functions),
        E::ErrorVariableNotFound(name, _) => variable(name, in_function),
        E::ErrorRuntime(value, _) => match value.clone().into_immutable_string() {
            Ok(text) if !text.is_empty() => text.to_string(),
            Ok(_) => "the script stopped here with an error of its own (throw)".into(),
            Err(kind) => {
                format!(
                    "the script stopped here with throw and {}, not a text",
                    a(kind)
                )
            }
        },
        E::ErrorStackOverflow(_) => format!(
            "functions call each other more than {CALLS_DEEP} deep; does one call itself without \
             an end?"
        ),
        E::ErrorTooManyVariables(_) => {
            format!("there are more than {VARIABLES} variables at once; use a list instead")
        }
        E::ErrorDataTooLarge(kind, _) => match kind.as_str() {
            k if k.contains("string") => {
                format!("a text grows over {TEXT_BYTES} bytes, the most a script may use")
            }
            k if k.contains("map") => {
                format!("an object map grows over {MAP_ENTRIES} entries, the most allowed")
            }
            _ => format!("a list grows over {LIST_ENTRIES} entries, the most allowed"),
        },
        E::ErrorArrayBounds(length, index, _) => format!(
            "there is no entry {index} in a list of {length}; the first one has the number 0"
        ),
        E::ErrorMismatchDataType(wanted, got, _) => {
            format!("{} is needed here, not {}", a(wanted), a(got))
        }
        E::ErrorAssignmentToConstant(name, _) => {
            format!("\"{name}\" is a constant and cannot change; use let instead of const")
        }
        E::ErrorFor(_) => "\"for\" needs a list or a range such as 1..=4 after \"in\"".into(),
        other => format!("the script stopped: {}", bare(other)),
    }
}

fn variable(name: &str, in_function: bool) -> String {
    let key = name.strip_prefix("VK_").unwrap_or(name);
    let layer = name.starts_with("MD_") || name.starts_with("LK_");
    if layer || name.starts_with("VK_") || Key::from_name(key).is_some() {
        return format!("\"{name}\" needs quotes around it: \"{name}\" is a text, not a variable")
            .replacen(&format!("\"{name}\" needs"), &format!("{name} needs"), 1);
    }
    let name = short(name);
    if in_function {
        return format!(
            "there is no variable \"{name}\" in this function; a function only sees its own \
             parameters and variables, so hand it over as a parameter"
        );
    }
    format!("there is no variable \"{name}\"; write let {name} = ... before this line")
}

/// Rhai's own words without the position, which is given apart.
fn bare(error: &EvalAltResult) -> String {
    let mut text = error.to_string();
    if error.position() != Position::NONE {
        if let Some(at) = text.rfind(" (line ") {
            text.truncate(at);
        }
    }
    short(&text).to_owned()
}

fn grammar(kind: &ParseErrorType) -> String {
    use ParseErrorType as P;
    match kind {
        P::MissingToken(token, why) => format!("\"{token}\" is missing {why}"),
        P::UnexpectedEOF => "the script ends too early; a bracket or a block is still open".into(),
        P::BadInput(LexError::UnterminatedString) => {
            "a text that begins here has no closing quote".into()
        }
        P::BadInput(LexError::ImproperSymbol(symbol, _)) if symbol == "eval" => {
            "eval() is not available; write the code itself, or use a function".into()
        }
        P::BadInput(LexError::StringTooLong(_)) | P::LiteralTooLarge(..) => format!(
            "this value is too large; a text may have {TEXT_BYTES} bytes and a list \
             {LIST_ENTRIES} entries"
        ),
        P::Reserved(word) => {
            format!("\"{word}\" is a word of the language and cannot be used as a name")
        }
        P::ExprTooDeep => "too many brackets or blocks inside each other here".into(),
        P::TooManyFunctions => format!("a script may have up to {FUNCTIONS} functions"),
        P::WrongFnDefinition => {
            "a function must be written at the top of the file, not inside a block".into()
        }
        P::LoopBreak => "break and continue only work inside a loop".into(),
        P::AssignmentToConstant(name) => {
            format!("\"{name}\" is a constant and cannot change; use let instead of const")
        }
        other => {
            let text = other.to_string();
            format!("this is not correct Rhai: {}", short(&text))
        }
    }
}
