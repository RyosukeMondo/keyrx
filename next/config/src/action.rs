//! The right-hand side of `Key = ...`.

use keyrx_engine::{Action, Hold, Key, Modifier, Typing, KEY_NAMES, NEVER, USUAL_LIMIT};
use toml_edit::{InlineTable, Value};

use crate::suggest::closest;

/// Milliseconds a key must be held when the file does not say.
pub const DEFAULT_AFTER_MS: u64 = USUAL_LIMIT / 1000;

const FORMS: &str = "a key (\"Escape\"), a combination (\"LCtrl+C\"), or one of \
{ tap, hold | hold_layer }, { layer }, { toggle }, { once }, { type }";

/// What keys are called elsewhere.
const OTHER_NAMES: &[(&str, &str)] = &[
    ("Esc", "Escape"),
    ("Return", "Enter"),
    ("Del", "Delete"),
    ("Ins", "Insert"),
    ("PgUp", "PageUp"),
    ("PgDn", "PageDown"),
    ("Ctrl", "LCtrl"),
    ("Control", "LCtrl"),
    ("Shift", "LShift"),
    ("Alt", "LAlt"),
    ("AltGr", "RAlt"),
    ("Win", "LMeta"),
    ("Super", "LMeta"),
    ("Cmd", "LMeta"),
    ("Meta", "LMeta"),
];

pub fn key(name: &str) -> Result<Key, String> {
    Key::from_name(name.trim()).ok_or_else(|| {
        let digit = format!("Num{}", name.trim());
        if Key::from_name(&digit).is_some() {
            return format!("there is no key \"{name}\"; did you mean \"{digit}\"?");
        }
        if name.contains('+') {
            return format!("\"{name}\" is a combination; only one key can stand here");
        }
        let other = OTHER_NAMES
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name.trim()));
        if let Some((_, ours)) = other {
            return format!("there is no key \"{name}\"; it is called \"{ours}\" here");
        }
        let names = KEY_NAMES.iter().map(|&(_, n)| n);
        match closest(name, names) {
            Some(near) => format!("there is no key \"{name}\"; did you mean \"{near}\"?"),
            None => format!("there is no key \"{name}\""),
        }
    })
}

/// Left of the `=`: a key, or the keys of a chord, `"J+K"`.
pub fn keys(name: &str) -> Result<(Key, Vec<Key>), String> {
    let mut keys = name.split('+').map(key);
    let first = keys.next().ok_or("there is no key")??;
    Ok((first, keys.collect::<Result<_, _>>()?))
}

/// Reads an action; `layer` turns a layer name into its id.
pub fn read(
    value: &Value,
    layer: &mut dyn FnMut(&str) -> keyrx_engine::LayerId,
) -> Result<Action, String> {
    match value {
        Value::String(text) => keys_sent(text.value()),
        Value::InlineTable(table) => read_table(table, layer),
        _ => Err(format!("expected {FORMS}")),
    }
}

/// `LCtrl+C`, or `!Shift+Quote`: Quote with every Shift up that is held.
fn keys_sent(text: &str) -> Result<Action, String> {
    let Some(rest) = text.trim_start().strip_prefix('!') else {
        return combination(text).map(Action::Keys);
    };
    let form = "only \"!Shift+\" can stand in front of a key, which is then sent without Shift";
    let (without, keys) = rest.split_once('+').ok_or(form)?;
    if without.trim() != Modifier::Shift.name() {
        return Err(form.into());
    }
    let keys = combination(keys)?;
    if keys.iter().any(|k| k.modifier() == Some(Modifier::Shift)) {
        return Err(format!("\"{text}\" asks for Shift and for no Shift"));
    }
    Ok(Action::Unshifted(keys))
}

fn combination(text: &str) -> Result<Vec<Key>, String> {
    let mut keys = Vec::new();
    for name in text.split('+') {
        let key = key(name)?;
        if keys.contains(&key) {
            let twice = "is twice in it; to type several keys use { type = [...] }";
            return Err(format!("\"{}\" {twice}", name.trim()));
        }
        keys.push(key);
    }
    Ok(keys)
}

/// `!nav` means "layer nav off" in conditions, so it cannot be a name.
pub fn layer_name(name: &str) -> Result<&str, String> {
    if name.is_empty() || name.starts_with('!') || name.trim() != name {
        return Err(format!(
            "\"{name}\" cannot be the name of a layer: no \"!\" in front and no spaces around it"
        ));
    }
    Ok(name)
}

fn modifier(name: &str) -> Result<Key, String> {
    let list = "LCtrl, LShift, LAlt, LMeta, RCtrl, RShift, RAlt or RMeta";
    key(name)?
        .is_modifier()
        .then_some(key(name)?)
        .ok_or_else(|| format!("\"once\" takes a modifier: {list}"))
}

fn read_table(
    table: &InlineTable,
    layer: &mut dyn FnMut(&str) -> keyrx_engine::LayerId,
) -> Result<Action, String> {
    let has = |name| table.contains_key(name);
    let kinds = ["layer", "toggle", "once", "type", "hold", "hold_layer"];
    let mut found = kinds.into_iter().filter(|k| has(k));
    let (Some(kind), None) = (found.next(), found.next()) else {
        return Err(format!("expected {FORMS}"));
    };
    let allowed: &[&str] = match kind {
        "hold" | "hold_layer" => &["tap", "after", "typing", "pause"],
        "once" => &["within", "after"],
        _ => &[],
    };
    if let Some((other, _)) = table
        .iter()
        .find(|(k, _)| *k != kind && !allowed.contains(k))
    {
        return Err(does_not_go(other, kind, allowed));
    }
    Ok(match kind {
        "layer" => Action::Layer(layer(layer_name(text(table, kind)?)?)),
        "toggle" => Action::Toggle(layer(layer_name(text(table, kind)?)?)),
        "once" => Action::Once {
            modifier: modifier(text(table, kind)?)?,
            timeout: millis(table, "within", 0)?,
            limit: millis(table, "after", DEFAULT_AFTER_MS)?,
        },
        "type" => {
            let keys = table.get(kind).and_then(Value::as_array);
            let keys = keys.ok_or("\"type\" takes a list of keys")?;
            let read = |v: &Value| key(v.as_str().ok_or("\"type\" takes a list of keys")?);
            Action::Type(keys.iter().map(read).collect::<Result<_, _>>()?)
        }
        _ => Action::TapHold {
            tap: if has("tap") {
                combination(text(table, "tap")?)?
            } else {
                Vec::new()
            },
            hold: if kind == "hold" {
                Hold::Key(key(text(table, kind)?)?)
            } else {
                Hold::Layer(layer(layer_name(text(table, kind)?)?))
            },
            limit: match table.get("after").map(Value::as_str) {
                Some(Some("never")) => NEVER,
                Some(Some(_)) => return Err(format!("{}, or \"never\"", takes_millis("after"))),
                _ => millis(table, "after", DEFAULT_AFTER_MS)?,
            },
            pause: millis(table, "pause", 0)?,
            typing: match table.get("typing").map(Value::as_str) {
                None | Some(Some("decides")) => Typing::Decides,
                Some(Some("at_once")) => Typing::AtOnce,
                Some(Some("ignored")) => Typing::Ignored,
                Some(Some("other_hand")) => Typing::OtherHand,
                Some(_) => {
                    let forms = "\"decides\", \"at_once\", \"ignored\" or \"other_hand\"";
                    return Err(format!("\"typing\" is {forms}"));
                }
            },
        },
    })
}

/// Says what could be written instead, so nobody has to look it up.
fn does_not_go(other: &str, kind: &str, allowed: &[&str]) -> String {
    let near = closest(other, allowed.iter().copied());
    let hint = match (near, allowed) {
        (Some(near), _) => format!("did you mean \"{near}\"?"),
        (None, []) => "nothing else goes with it".into(),
        (None, _) => format!("these do: {}", allowed.join(", ")),
    };
    format!("\"{other}\" does not go with \"{kind}\"; {hint}")
}

fn text<'t>(table: &'t InlineTable, name: &str) -> Result<&'t str, String> {
    table
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("\"{name}\" takes a name in quotes"))
}

fn millis(table: &InlineTable, name: &str, default: u64) -> Result<u64, String> {
    let Some(value) = table.get(name) else {
        return Ok(default * 1000);
    };
    whole_millis(value).ok_or_else(|| takes_millis(name))
}

pub fn takes_millis(name: &str) -> String {
    format!("\"{name}\" takes milliseconds, 0 to 65535")
}

/// Whole milliseconds as microseconds.
pub fn whole_millis(value: &Value) -> Option<u64> {
    let ms = u64::try_from(value.as_integer()?).ok()?;
    (ms <= 65_535).then_some(ms * 1000)
}
