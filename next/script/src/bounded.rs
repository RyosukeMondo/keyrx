//! Rhai's own functions whose result can be far larger than what they are
//! given, or that can stop the program, with a bound.
//!
//! The memory of a script is looked at between its steps, so a single call must
//! not need much more than the values there are. Rhai's other functions give at
//! most a few times that, or ask for the limits first.

use std::cmp::Ordering;

use rhai::{Array, Dynamic, Engine, EvalAltResult, FnPtr, ImmutableString, Map, NativeCallContext};

use crate::api::Answer;
use crate::limits::{COPIES_BYTES, LIST_ENTRIES, MAP_ENTRIES, TEXT_BYTES};

pub fn register(engine: &mut Engine) {
    engine.register_fn("replace", |t: &mut ImmutableString, a: &str, b: &str| {
        replace(t, a, b)
    });
    engine.register_fn("replace", |t: &mut ImmutableString, a: &str, b: char| {
        replace(t, a, b.encode_utf8(&mut [0; 4]))
    });
    engine.register_fn("replace", |t: &mut ImmutableString, a: char, b: &str| {
        replace(t, a.encode_utf8(&mut [0; 4]), b)
    });
    engine.register_fn("replace", |t: &mut ImmutableString, a: char, b: char| {
        let (mut from, mut to) = ([0; 4], [0; 4]);
        replace(t, a.encode_utf8(&mut from), b.encode_utf8(&mut to))
    });
    engine.register_fn("to_json", |map: &mut Map| -> Answer<String> {
        let mut json = Json(String::new());
        json.map(map)?;
        Ok(json.0)
    });
    engine.register_fn("pad", pad);
    engine.register_fn("sort", sort_by);
    engine.register_fn("sort", sort);
}

fn too_large() -> Box<EvalAltResult> {
    larger("Length of string")
}

fn larger(what: &str) -> Box<EvalAltResult> {
    EvalAltResult::ErrorDataTooLarge(what.into(), rhai::Position::NONE).into()
}

fn replace(text: &mut ImmutableString, from: &str, to: &str) -> Answer {
    if text.is_empty() {
        return Ok(());
    }
    let found = text.matches(from).count();
    let kept = text.len().saturating_sub(found.saturating_mul(from.len()));
    if kept.saturating_add(found.saturating_mul(to.len())) > TEXT_BYTES {
        return Err(too_large());
    }
    *text = text.replace(from, to).into();
    Ok(())
}

/// What a value holds, with all values in it.
#[derive(Default)]
struct Size {
    /// As Rhai counts for its limits: not what a function keeps.
    list: usize,
    map: usize,
    text: usize,
    /// What a copy takes, about, with what functions keep. Texts and shared
    /// values are not copied.
    bytes: usize,
}

impl Size {
    fn add(&mut self, value: &Dynamic, kept: bool) {
        self.bytes += size_of::<Dynamic>();
        if value.is_shared() {
            return;
        }
        let counted = usize::from(!kept);
        if let Some(list) = value.read_lock::<Array>() {
            self.list += list.len() * counted;
            list.iter().for_each(|value| self.add(value, kept));
        } else if let Some(map) = value.read_lock::<Map>() {
            self.map += map.len() * counted;
            // The name of an entry and its share of the tree.
            self.bytes += map.len() * 2 * size_of::<ImmutableString>().max(24);
            map.values().for_each(|value| self.add(value, kept));
        } else if let Some(bytes) = value.read_lock::<rhai::Blob>() {
            self.list += bytes.len() * counted;
            self.bytes += bytes.len();
        } else if let Some(text) = value.read_lock::<ImmutableString>() {
            self.text += text.len() * counted;
        } else if let Some(function) = value.read_lock::<FnPtr>() {
            self.bytes += size_of::<FnPtr>();
            function
                .iter_curry()
                .for_each(|value| self.add(value, true));
        }
    }
}

/// `list.pad(length, value)`: the only function that copies a value many
/// times. The one of Rhai does not see what a function keeps.
fn pad(list: &mut Array, length: i64, value: Dynamic) -> Answer {
    let missing = usize::try_from(length).unwrap_or(0);
    let missing = missing.saturating_sub(list.len());
    if missing == 0 {
        return Ok(());
    }
    let (mut now, mut one) = (Size::default(), Size::default());
    now.list = list.len();
    list.iter().for_each(|value| now.add(value, false));
    one.add(&value, false);
    let all = |now: usize, one: usize| one.saturating_mul(missing).saturating_add(now);
    if all(now.text, one.text) > TEXT_BYTES {
        return Err(too_large());
    }
    if all(now.list, one.list.saturating_add(1)) > LIST_ENTRIES {
        return Err(larger("Size of array/BLOB"));
    }
    if all(now.map, one.map) > MAP_ENTRIES {
        return Err(larger("Size of object map"));
    }
    if all(0, one.bytes) > COPIES_BYTES {
        let text = format!(
            "pad() would copy a function with all it keeps {missing} times, more than {} MB; put \
             a smaller one into the list",
            COPIES_BYTES / 1024 / 1024
        );
        return Err(EvalAltResult::ErrorRuntime(text.into(), rhai::Position::NONE).into());
    }
    list.resize(list.len() + missing, value);
    Ok(())
}

/// JSON as Rhai writes it. A function has the values it keeps with it, and
/// they can share others: 60 small steps make a text without an end.
struct Json(String);

impl Json {
    fn add(&mut self, text: &str) -> Answer {
        if self.0.len() + text.len() > TEXT_BYTES {
            return Err(too_large());
        }
        self.0.push_str(text);
        Ok(())
    }

    fn map(&mut self, map: &Map) -> Answer {
        self.add("{")?;
        for (at, (key, value)) in map.iter().enumerate() {
            self.add(if at > 0 { "," } else { "" })?;
            self.add(&format!("{key:?}:"))?;
            self.value(value)?;
        }
        self.add("}")
    }

    fn list<'a>(&mut self, values: impl Iterator<Item = &'a Dynamic>) -> Answer {
        for (at, value) in values.enumerate() {
            self.add(if at > 0 { "," } else { "" })?;
            self.value(value)?;
        }
        self.add("]")
    }

    fn value(&mut self, value: &Dynamic) -> Answer {
        if value.is_shared() {
            self.value(&value.flatten_clone())
        } else if value.is_unit() {
            self.add("null")
        } else if let Some(function) = value.read_lock::<FnPtr>() {
            let name = format!("{:?}", function.fn_name());
            if !function.is_curried() {
                return self.add(&name);
            }
            self.add("[")?;
            self.add(&name)?;
            self.add(",")?;
            self.list(function.iter_curry())
        } else if let Some(map) = value.read_lock::<Map>() {
            self.map(&map)
        } else if let Some(list) = value.read_lock::<Array>() {
            self.add("[")?;
            self.list(list.iter())
        } else if let Some(bytes) = value.read_lock::<rhai::Blob>() {
            let bytes: Vec<String> = bytes.iter().map(ToString::to_string).collect();
            self.add(&format!("[{}]", bytes.join(",")))
        } else {
            self.add(&format!("{value:?}"))
        }
    }
}

/// `list.sort(|a, b| ...)`. The one of Rhai ends with a message on the
/// terminal when the answers contradict each other. As there, a mistake in the
/// function is no mistake of the script, except for the limits.
fn sort_by(ctx: NativeCallContext, list: &mut Array, compare: FnPtr) -> Answer {
    sorted(list, &mut |a, b| {
        let answer = compare.call_within_context::<Dynamic>(&ctx, (a.clone(), b.clone()));
        let answer = match answer {
            Err(error) if !error.is_catchable() => return Err(error),
            answer => answer.ok(),
        };
        let number = answer.and_then(|v| match v.as_bool() {
            Ok(first) => Some(if first { -1 } else { 1 }),
            Err(_) => v.as_int().ok(),
        });
        Ok(number.map_or_else(|| a.type_id().cmp(&b.type_id()), |n| n.cmp(&0)))
    })
}

fn sort(list: &mut Array) -> Answer {
    let mut kinds = list.iter().map(Dynamic::type_id);
    let first = kinds.next();
    if kinds.any(|kind| Some(kind) != first) {
        let text = "sort() cannot be called with elements of different types";
        let nowhere = rhai::Position::NONE;
        return Err(EvalAltResult::ErrorFunctionNotFound(text.into(), nowhere).into());
    }
    sorted(list, &mut |a, b| {
        Ok(if let (Ok(a), Ok(b)) = (a.as_int(), b.as_int()) {
            a.cmp(&b)
        } else if let (Ok(a), Ok(b)) = (a.as_float(), b.as_float()) {
            a.partial_cmp(&b).unwrap_or(Ordering::Equal)
        } else if let (Ok(a), Ok(b)) = (a.as_char(), b.as_char()) {
            a.cmp(&b)
        } else if let (Ok(a), Ok(b)) = (a.as_bool(), b.as_bool()) {
            a.cmp(&b)
        } else if let (Some(a), Some(b)) = (
            a.read_lock::<ImmutableString>(),
            b.read_lock::<ImmutableString>(),
        ) {
            a.cmp(&*b)
        } else {
            Ordering::Equal
        })
    })
}

type Compare<'c> = dyn FnMut(&Dynamic, &Dynamic) -> Answer<Ordering> + 'c;

/// Merges sorted halves. Only "less" counts, as for Rhai: with `|a, b| a < b`
/// equal values are never less, so they keep their order. Any answers give some
/// order.
fn sorted(list: &mut Array, compare: &mut Compare) -> Answer {
    if list.len() < 2 {
        return Ok(());
    }
    let mut right = list.split_off(list.len() / 2);
    sorted(list, compare)?;
    sorted(&mut right, compare)?;
    let mut left = std::mem::take(list).into_iter().peekable();
    let mut right = right.into_iter().peekable();
    while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
        let next = if compare(b, a)? == Ordering::Less {
            right.next()
        } else {
            left.next()
        };
        list.extend(next);
    }
    list.extend(left);
    list.extend(right);
    Ok(())
}
