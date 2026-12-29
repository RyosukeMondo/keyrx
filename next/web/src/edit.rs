//! Changes as JSON: what a screen keeps instead of a whole new file.
//!
//! A change says where, what was there and what is there now:
//!
//! ```json
//! { "what": "rule", "match": "*", "key": "H", "with": [], "when": [],
//!   "was": null, "now": { "do": "keys", "keys": ["Left"] } }
//! { "what": "chord_within", "match": "*", "was": 50, "now": 60 }
//! { "what": "hand", "match": "*", "key": "B", "was": null, "now": "right" }
//! { "what": "keyboard", "match": "*pad*", "was": null, "now": { "before": null } }
//! ```
//!
//! A rule can also have `was_before` and `now_before`, the conditions of the
//! rule for the same key that is tried next, where that is not the usual one.

use keyrx_config::{Change, Changes, EditError, KeyboardIs, Place, Problem, RuleIs, There, Unfit};
use keyrx_engine::{Action, Key, Term};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::files::shaped;
use crate::shape::{self, from_keymap, ActionShape, Maker, SideShape, TermShape};

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
// Short lists that live as long as one call.
#[allow(clippy::large_enum_variant)]
enum ChangeShape {
    Rule {
        #[serde(rename = "match")]
        pattern: String,
        key: String,
        #[serde(default)]
        with: Vec<String>,
        #[serde(default)]
        when: Vec<TermShape>,
        was: Option<ActionShape>,
        now: Option<ActionShape>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        was_before: Option<Vec<TermShape>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        now_before: Option<Vec<TermShape>>,
    },
    ChordWithin {
        #[serde(rename = "match")]
        pattern: String,
        was: u64,
        now: u64,
    },
    ExactModifiers {
        #[serde(rename = "match")]
        pattern: String,
        was: bool,
        now: bool,
    },
    Hand {
        #[serde(rename = "match")]
        pattern: String,
        key: String,
        was: Option<SideShape>,
        now: Option<SideShape>,
    },
    Keyboard {
        #[serde(rename = "match")]
        pattern: String,
        was: Option<SpotShape>,
        now: Option<SpotShape>,
    },
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
struct SpotShape {
    /// The pattern of the keyboard that follows, if not the usual one.
    #[serde(default)]
    before: Option<String>,
}

fn shape_of(layers: &[String], change: &Change) -> ChangeShape {
    let action = |is: &Option<RuleIs>| is.as_ref().map(|r| shape::action(layers, &r.action));
    let before = |is: &Option<RuleIs>| {
        let before = is.as_ref().and_then(|r| r.before.as_ref());
        before.map(|terms| shape::terms(layers, terms))
    };
    let spot = |is: &Option<KeyboardIs>| {
        let before = is.as_ref().map(|k| k.before.clone());
        before.map(|before| SpotShape { before })
    };
    let pattern = change.keyboard().to_owned();
    match change {
        Change::Rule { at, was, now } => {
            let mut keys = shape::names(&at.keys).into_iter();
            ChangeShape::Rule {
                pattern,
                key: keys.next().unwrap_or_default(),
                with: keys.collect(),
                when: shape::terms(layers, &at.when),
                was: action(was),
                now: action(now),
                was_before: before(was),
                now_before: before(now),
            }
        }
        Change::ChordTime { was, now, .. } => ChangeShape::ChordWithin {
            pattern,
            was: was / 1000,
            now: now / 1000,
        },
        Change::ExactModifiers { was, now, .. } => ChangeShape::ExactModifiers {
            pattern,
            was: *was,
            now: *now,
        },
        Change::Hand { key, was, now, .. } => ChangeShape::Hand {
            pattern,
            key: shape::name(*key),
            was: was.map(shape::side_of),
            now: now.map(shape::side_of),
        },
        Change::Keyboard { was, now, .. } => ChangeShape::Keyboard {
            pattern,
            was: spot(was),
            now: spot(now),
        },
    }
}

fn change_of(maker: &mut Maker, shape: &ChangeShape) -> Result<Change, String> {
    let spot = |is: &Option<SpotShape>| {
        let before = is.as_ref().map(|k| k.before.clone());
        before.map(|before| KeyboardIs { before })
    };
    Ok(match shape {
        ChangeShape::Rule {
            pattern,
            key,
            with,
            when,
            was,
            now,
            was_before,
            now_before,
        } => {
            let mut keys = vec![shape::key(key)?];
            keys.extend(shape::keys(with)?);
            let mut is = |action: &Option<ActionShape>, before: &Option<Vec<TermShape>>| {
                let Some(action) = action else {
                    return Ok(None);
                };
                let before = before.as_ref();
                let before = before.map(|b| b.iter().map(|t| maker.term(t)).collect());
                let before = before.transpose()?;
                let action = maker.action(action)?;
                Ok::<_, String>(Some(RuleIs { action, before }))
            };
            let (was, now) = (is(was, was_before)?, is(now, now_before)?);
            let at = Place {
                keyboard: pattern.clone(),
                keys,
                when: (when.iter().map(|t| maker.term(t))).collect::<Result<_, _>>()?,
            };
            Change::Rule { at, was, now }
        }
        ChangeShape::ChordWithin { pattern, was, now } => Change::ChordTime {
            keyboard: pattern.clone(),
            was: shape::micros(*was),
            now: shape::micros(*now),
        },
        ChangeShape::ExactModifiers { pattern, was, now } => Change::ExactModifiers {
            keyboard: pattern.clone(),
            was: *was,
            now: *now,
        },
        ChangeShape::Hand {
            pattern,
            key,
            was,
            now,
        } => Change::Hand {
            keyboard: pattern.clone(),
            key: shape::key(key)?,
            was: was.map(shape::side),
            now: now.map(shape::side),
        },
        ChangeShape::Keyboard { pattern, was, now } => Change::Keyboard {
            keyboard: pattern.clone(),
            was: spot(was),
            now: spot(now),
        },
    })
}

fn read(changes: &str) -> Result<Changes, String> {
    let shapes: Vec<ChangeShape> = serde_json::from_str(changes).map_err(|e| e.to_string())?;
    let mut maker = Maker::default();
    let list = shapes.iter().map(|s| change_of(&mut maker, s));
    let list = list.collect::<Result<_, _>>()?;
    let layers = maker.layers;
    Ok(Changes { layers, list })
}

fn list(changes: &Changes) -> Value {
    let shapes = changes.list.iter().map(|c| shape_of(&changes.layers, c));
    json!(shapes.collect::<Vec<_>>())
}

/// `{"rule": action or null}`, `{"chord_within": 60}`, `{"exact_modifiers": true}`,
/// `{"hand": "left" or null}`,
/// `{"keyboard": true}`, or `{"more_rules": 2}`.
fn there(layers: &[String], there: &There) -> Value {
    let action = |a: &Action| shape::action(layers, a);
    match there {
        There::Rule(now) => json!({"rule": now.as_ref().map(action)}),
        There::ChordTime(now) => json!({"chord_within": now / 1000}),
        There::ExactModifiers(is) => json!({"exact_modifiers": is}),
        There::Hand(now) => json!({"hand": now.map(shape::side_of)}),
        There::Keyboard(is) => json!({"keyboard": is}),
        There::More { rules } => json!({"more_rules": rules}),
    }
}

/// The changes from one keymap in JSON to another, `[]` if both do the same.
///
/// # Errors
///
/// When one of them is not a keymap in JSON.
#[wasm_bindgen]
pub fn changes(from: &str, to: &str) -> Result<String, String> {
    let changes = keyrx_config::changes(&shaped(from)?, &shaped(to)?);
    Ok(list(&changes).to_string())
}

/// The changes that take `changes` back.
///
/// # Errors
///
/// When they are not changes in JSON.
#[wasm_bindgen]
pub fn inverse(changes: &str) -> Result<String, String> {
    Ok(list(&read(changes)?.inverse()).to_string())
}

/// A keymap in JSON with `changes` made in it.
///
/// # Errors
///
/// Like [`edit`], with `why` = `unfit`, or a text if something is not JSON.
#[wasm_bindgen]
pub fn apply(keymap: &str, changes: &str) -> Result<String, String> {
    let made = keyrx_config::apply(&read(changes)?, &shaped(keymap)?);
    let keymap = made.map_err(|e| unfit(&e).to_string())?;
    serde_json::to_string(&from_keymap(&keymap)).map_err(|e| e.to_string())
}

/// `{ "applies": [change], "already_there": [change], "conflicts": [{ "change",
/// "there", "options": ["after"], "mine": change or null }] }` for `changes` and
/// the keymap in JSON that they are to be made in now. To let the own side win,
/// add `mine` behind `applies`.
///
/// # Errors
///
/// When something is not JSON of its kind.
#[wasm_bindgen]
pub fn rebase(changes: &str, base: &str) -> Result<String, String> {
    let rebased = keyrx_config::rebase(&read(changes)?, &shaped(base)?);
    let layers = &rebased.applies.layers;
    let conflicts = rebased.conflicts.iter().map(|c| {
        json!({
            "change": shape_of(layers, &c.change),
            "there": there(layers, &c.there),
            "options": c.options,
            "mine": c.mine.as_ref().map(|m| shape_of(layers, m)),
        })
    });
    let conflicts: Vec<Value> = conflicts.collect();
    Ok(json!({
        "applies": list(&rebased.applies),
        "already_there": list(&rebased.already_there),
        "conflicts": conflicts,
    })
    .to_string())
}

/// `now` without what `wrote` changed in `was`, the lines that went back in
/// their places; nothing if both wrote the same. See [`keyrx_config::take_back`].
#[wasm_bindgen]
#[must_use]
pub fn take_back(now: &str, wrote: &str, was: &str) -> Option<String> {
    keyrx_config::take_back(now, wrote, was)
}

/// Makes `changes` in the text of a file: `{ "text", "removed": [{ "line",
/// "text", "match", "rule": { "key", "with", "when" } or null }] }`. `removed`
/// are the comments that are gone.
///
/// # Errors
///
/// `{ "why", "message" }` in JSON; nothing is changed then. `why` is `not_read`
/// or `would_not_read` (with `problems`), `unfit` (the file says something else
/// than the changes began with: `change` is the number of the first, from 0, and
/// `there` as in [`rebase`]), `cannot_say` or `not_in_place`.
#[wasm_bindgen]
pub fn edit(text: &str, changes: &str) -> Result<String, String> {
    let edited = keyrx_config::edit(text, &read(changes)?).map_err(|e| failed(&e).to_string())?;
    let layers = &edited.layers;
    let rule = |(keys, when): &(Vec<Key>, Vec<Term>)| {
        let mut names = shape::names(keys).into_iter();
        json!({
            "key": names.next(),
            "with": names.collect::<Vec<_>>(),
            "when": shape::terms(layers, when),
        })
    };
    let removed = edited.removed.iter().map(|r| {
        json!({"line": r.line, "text": r.text, "match": r.keyboard,
            "rule": r.rule.as_ref().map(rule)})
    });
    let removed: Vec<Value> = removed.collect();
    Ok(json!({"text": edited.text, "removed": removed}).to_string())
}

fn unfit(unfit: &Unfit) -> Value {
    json!({"why": "unfit", "message": unfit.to_string(), "change": unfit.change,
        "there": there(&unfit.layers, &unfit.there)})
}

fn failed(error: &EditError) -> Value {
    let message = error.to_string();
    let with = |why: &str, problems: &[Problem]| {
        let list = problems
            .iter()
            .map(|p| json!({"line": p.line, "message": p.message}));
        json!({"why": why, "message": message, "problems": list.collect::<Vec<_>>()})
    };
    match error {
        EditError::NotRead(problems) => with("not_read", problems),
        EditError::WouldNotRead(problems) => with("would_not_read", problems),
        EditError::Unfit(e) => unfit(e),
        EditError::CannotSay(_) => json!({"why": "cannot_say", "message": message}),
        EditError::NotInPlace(_) => json!({"why": "not_in_place", "message": message}),
    }
}
