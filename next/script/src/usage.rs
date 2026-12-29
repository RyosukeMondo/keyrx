//! What each function takes, for the message when a call does not fit.

use keyrx_config::closest;

use crate::api::a;
use crate::names::short;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Number,
    List,
    Flag,
    Map,
}

use Kind::{Flag, List, Map, Number, Text};

type Parameters = &'static [(&'static str, &'static [Kind])];

const KEY: (&str, &[Kind]) = ("key", &[Text]);
const HOLD: (&str, &[Kind]) = ("hold", &[Text]);
const TIME: (&str, &[Kind]) = ("milliseconds", &[Number]);
const TAP: (&str, &[Kind]) = ("tap", &[Text]);
const MORE: (&str, &[Kind]) = ("options", &[Map]);
const NAME: (&str, &[Kind]) = ("name", &[Text]);

/// Every function of a script: name, parameters, how many of them can be left
/// out. `docs/rebuild/25-scripts.md` describes each.
const FUNCTIONS: &[(&str, Parameters, usize)] = &[
    ("device_start", &[NAME], 0),
    ("device_end", &[], 0),
    ("map", &[KEY, ("to", &[Text])], 0),
    ("tap_hold", &[KEY, TAP, HOLD, TIME, MORE], 2),
    ("tap_hold_timeout_only", &[KEY, TAP, HOLD, TIME, MORE], 1),
    ("hold_only", &[KEY, HOLD, TIME], 1),
    ("one_shot", &[KEY, ("modifier", &[Text]), TIME, MORE], 2),
    ("chord", &[("keys", &[List]), ("to", &[Text])], 0),
    ("chord_within", &[TIME], 0),
    ("hands", &[("side", &[Text]), ("keys", &[List])], 0),
    ("sequence", &[KEY, ("keys", &[List])], 0),
    ("when_start", &[("condition", &[Text, List])], 0),
    ("when_end", &[], 0),
    ("when_not_start", &[("condition", &[Text])], 0),
    ("when_not_end", &[], 0),
    ("when_device_start", &[NAME], 0),
    ("when_device_end", &[], 0),
    ("when_app_start", &[("name", &[Text, List])], 0),
    ("when_app_end", &[], 0),
    ("with_shift", &[KEY], 0),
    ("with_ctrl", &[KEY], 0),
    ("with_alt", &[KEY], 0),
    ("with_win", &[KEY], 0),
    (
        "with_mods",
        &[
            KEY,
            ("shift", &[Flag]),
            ("ctrl", &[Flag]),
            ("alt", &[Flag]),
            ("win", &[Flag]),
        ],
        0,
    ),
    ("without_shift", &[KEY], 0),
    ("exact_modifiers", &[], 0),
    ("load", &[("file", &[Text])], 0),
];

/// The names of all functions this crate adds to Rhai.
pub fn functions() -> impl Iterator<Item = &'static str> {
    FUNCTIONS.iter().map(|(name, ..)| *name)
}

/// Explains Rhai's "function not found"; `signature` is `name (types)`.
pub fn explain(signature: &str, own: &[String]) -> String {
    let (name, types) = signature.split_once(" (").unwrap_or((signature, ""));
    let types = types.trim_end_matches(')');
    let got: Vec<&str> = types.split(", ").filter(|t| !t.is_empty()).collect();
    let Some((_, parameters, optional)) = FUNCTIONS.iter().find(|(n, ..)| *n == name) else {
        return unknown(name, &got, own);
    };
    let names: Vec<&str> = parameters.iter().map(|(name, _)| *name).collect();
    let usage = format!("{name}({})", names.join(", "));
    let most = parameters.len();
    let least = most - optional;
    if got.len() < least || got.len() > most {
        let wanted = match (least, most) {
            (_, 0) => "nothing".to_owned(),
            (1, 1) => "1 value".to_owned(),
            (l, m) if l == m => format!("{m} values"),
            (l, m) if l + 1 == m => format!("{l} or {m} values"),
            (l, m) => format!("{l} to {m} values"),
        };
        return format!("{usage} takes {wanted} in its brackets, not {}", got.len());
    }
    let wrong = parameters.iter().zip(&got).find(|((_, kinds), got)| {
        let fits = |kind: &Kind| match kind {
            Text => a(got) == "a text",
            Number => **got == "i64",
            List => **got == "array",
            Flag => **got == "bool",
            Map => **got == "map",
        };
        !kinds.iter().any(fits)
    });
    match wrong {
        Some(((parameter, kinds), got)) => {
            let wanted = match kinds.first() {
                Some(Number) => "a whole number",
                Some(List) => "a list such as [\"VK_A\", \"VK_B\"]",
                Some(Flag) => "true or false",
                Some(Map) => "an object map such as #{ pause: 150 }",
                _ => "a text in quotes",
            };
            format!("in {usage}, \"{parameter}\" is {wanted}, not {}", a(got))
        }
        None => format!("{usage} cannot be called like this"),
    }
}

fn unknown(name: &str, got: &[&str], own: &[String]) -> String {
    if own.iter().any(|n| n == name) {
        return format!(
            "the function {name}() of this script does not take {} values",
            got.len()
        );
    }
    let candidates = FUNCTIONS.iter().map(|(name, ..)| *name);
    let candidates = candidates.chain(own.iter().map(String::as_str));
    match closest(name, candidates) {
        Some(near) => format!(
            "there is no function {}(); did you mean {near}()?",
            short(name)
        ),
        None => {
            let operator = !name.starts_with(|c: char| c.is_alphabetic() || c == '_');
            let kinds: Vec<&str> = got.iter().map(|kind| a(kind)).collect();
            if operator {
                format!("\"{name}\" does not work with {}", kinds.join(" and "))
            } else if kinds.is_empty() {
                format!("there is no function {}()", short(name))
            } else {
                format!(
                    "there is no function {}() that takes {}",
                    short(name),
                    kinds.join(" and ")
                )
            }
        }
    }
}
