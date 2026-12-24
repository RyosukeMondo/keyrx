//! Keymap to text.

use std::fmt::{self, Write as _};

use keyrx_engine::{
    Action, Block, Hand, Hold, Key, Keymap, LayerId, Micros, Rule, Term, Typing, USUAL_CHORD_TIME,
};
use toml_edit::Value;

use crate::action::DEFAULT_AFTER_MS;
use crate::parse::HANDS;

/// A keymap that the file format cannot say.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WriteError {
    /// Two rules for one key under the same condition.
    Twice(Key),
    /// A masked or unknown key.
    NoName(Key),
    /// A rule that asks for two keyboards at once.
    TwoKeyboards,
    /// Applications in a way the file has no words for.
    Apps,
    /// A time that is not a whole number of milliseconds.
    NotMillis(Micros),
    /// A layer id outside the keymap.
    NoLayer(LayerId),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Twice(key) => write!(f, "{key:?} has two rules for the same condition"),
            Self::NoName(key) => write!(f, "{key:?} has no name"),
            Self::TwoKeyboards => write!(f, "a rule asks for two keyboards at once"),
            Self::Apps => write!(f, "a rule asks for applications in a way a file cannot"),
            Self::NotMillis(time) => write!(f, "{time} µs is not a number of milliseconds"),
            Self::NoLayer(layer) => write!(f, "{layer:?} does not exist"),
        }
    }
}

impl std::error::Error for WriteError {}

type Written<T> = Result<T, WriteError>;

/// Writes `keymap` as a configuration file.
///
/// # Errors
///
/// When the format has no way to say it.
pub fn write(keymap: &Keymap) -> Written<String> {
    let mut out = String::from("version = 1\n");
    for block in &keymap.blocks {
        write_block(&mut out, keymap, block)?;
    }
    Ok(out)
}

fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}

/// Left of the `=`.
fn title(rule: &Rule) -> Written<String> {
    let names: Vec<_> = rule.keys().map(name).collect::<Written<_>>()?;
    let title = names.join("+");
    Ok(if rule.is_chord() {
        quoted(&title)
    } else {
        title
    })
}

fn write_block(out: &mut String, keymap: &Keymap, block: &Block) -> Written<()> {
    let _ = writeln!(out, "\n[[keyboard]]\nmatch = {}", quoted(&block.pattern));
    if block.chord_time() != USUAL_CHORD_TIME {
        let _ = writeln!(out, "chord_within = {}", millis(block.chord_time())?);
    }
    write_hands(out, block.hands())?;
    // Rules with the same condition form one group, unless a group in between
    // has the same key: rules for one key keep their order.
    let mut groups: Vec<(&[Term], Vec<&Rule>)> = vec![(&[], Vec::new())];
    for rule in block.rules() {
        let same = |(when, _): &(&[Term], Vec<&Rule>)| *when == rule.when;
        let has_key = |(_, rules): &(&[Term], Vec<&Rule>)| rules.iter().any(|r| r.same_keys(rule));
        let at = groups.iter().rposition(same);
        let at = at.filter(|&at| rule.when.is_empty() || !groups.iter().skip(at + 1).any(has_key));
        match at.and_then(|at| groups.get_mut(at)) {
            Some((_, rules)) => rules.push(rule),
            None => groups.push((&rule.when, vec![rule])),
        }
    }
    for (when, rules) in groups {
        if when.is_empty() {
            out.push_str("\n[keyboard.keys]\n");
        } else {
            out.push_str("\n[[keyboard.when]]\n");
            write_terms(out, keymap, when)?;
            out.push_str("[keyboard.when.keys]\n");
        }
        let mut seen: Vec<&Rule> = Vec::new();
        for rule in rules {
            if seen.iter().any(|r| r.same_keys(rule)) {
                return Err(WriteError::Twice(rule.key));
            }
            seen.push(rule);
            let action = action(keymap, &rule.action)?;
            let _ = writeln!(out, "{} = {action}", title(rule)?);
        }
    }
    Ok(())
}

fn write_hands(out: &mut String, hands: &[(Key, Hand)]) -> Written<()> {
    if hands.is_empty() {
        return Ok(());
    }
    out.push_str("\n[keyboard.hands]\n");
    for (setting, hand) in HANDS {
        let of = hands.iter().filter(|(_, h)| *h == hand);
        let keys: Written<Vec<_>> = of.map(|&(key, _)| Ok(quoted(name(key)?))).collect();
        let keys = keys?;
        if !keys.is_empty() {
            let _ = writeln!(out, "{setting} = [{}]", keys.join(", "));
        }
    }
    Ok(())
}

fn write_terms(out: &mut String, keymap: &Keymap, when: &[Term]) -> Written<()> {
    let bang = |is: bool| if is { "" } else { "!" };
    let (mut layers, mut languages) = (Vec::new(), Vec::new());
    let (mut devices, mut apps) = (Vec::new(), Vec::new());
    let mut wanted = 0;
    for term in when {
        match term {
            Term::Layer(id, on) => {
                layers.push(quoted(&format!("{}{}", bang(*on), layer(keymap, *id)?)));
            }
            Term::Ime(on) => {
                let _ = writeln!(out, "ime = {on}");
            }
            Term::Language(tag, is) => languages.push(quoted(&format!("{}{tag}", bang(*is)))),
            Term::Device(pattern) => devices.push(quoted(pattern)),
            Term::App(names, is) => {
                wanted += usize::from(*is);
                let wrong = |n: &String| n.is_empty() || (*is && n.starts_with('!'));
                // One list says "one of these" once; no list says "none".
                if wanted > 1 || names.is_empty() || names.iter().any(wrong) {
                    return Err(WriteError::Apps);
                }
                apps.extend(names.iter().map(|n| quoted(&format!("{}{n}", bang(*is)))));
            }
        }
    }
    if devices.len() > 1 {
        return Err(WriteError::TwoKeyboards);
    }
    for (setting, names) in [
        ("layer", layers),
        ("language", languages),
        ("device", devices),
        ("app", apps),
    ] {
        match names.as_slice() {
            [] => {}
            [name] => {
                let _ = writeln!(out, "{setting} = {name}");
            }
            names => {
                let _ = writeln!(out, "{setting} = [{}]", names.join(", "));
            }
        }
    }
    Ok(())
}

fn name(key: Key) -> Written<&'static str> {
    key.name().ok_or(WriteError::NoName(key))
}

fn millis(time: Micros) -> Written<u64> {
    if time.is_multiple_of(1000) {
        Ok(time / 1000)
    } else {
        Err(WriteError::NotMillis(time))
    }
}

fn layer(keymap: &Keymap, id: LayerId) -> Written<&str> {
    let name = keymap.layers.get(usize::from(id.0));
    name.map(String::as_str).ok_or(WriteError::NoLayer(id))
}

fn action(keymap: &Keymap, action: &Action) -> Written<String> {
    let names = |keys: &[Key]| keys.iter().map(|&k| name(k)).collect::<Written<Vec<_>>>();
    Ok(match action {
        Action::Keys(keys) => quoted(&names(keys)?.join("+")),
        Action::Type(keys) => {
            let keys: Vec<_> = names(keys)?.into_iter().map(quoted).collect();
            format!("{{ type = [{}] }}", keys.join(", "))
        }
        Action::Layer(id) => format!("{{ layer = {} }}", quoted(layer(keymap, *id)?)),
        Action::Toggle(id) => format!("{{ toggle = {} }}", quoted(layer(keymap, *id)?)),
        Action::Once {
            modifier,
            timeout,
            limit,
        } => {
            let mut parts = vec![format!("once = {}", quoted(name(*modifier)?))];
            for (setting, time, usual) in
                [("within", timeout, 0), ("after", limit, DEFAULT_AFTER_MS)]
            {
                let ms = millis(*time)?;
                if ms != usual {
                    parts.push(format!("{setting} = {ms}"));
                }
            }
            format!("{{ {} }}", parts.join(", "))
        }
        Action::TapHold {
            tap,
            hold,
            limit,
            typing,
            pause,
        } => {
            let mut parts = Vec::new();
            if let Some(tap) = tap {
                parts.push(format!("tap = {}", quoted(name(*tap)?)));
            }
            parts.push(match hold {
                Hold::Key(key) => format!("hold = {}", quoted(name(*key)?)),
                Hold::Layer(id) => format!("hold_layer = {}", quoted(layer(keymap, *id)?)),
            });
            let limit = millis(*limit)?;
            if limit != DEFAULT_AFTER_MS {
                parts.push(format!("after = {limit}"));
            }
            match typing {
                Typing::Decides => {}
                Typing::Ignored => parts.push("typing = \"ignored\"".into()),
                Typing::OtherHand => parts.push("typing = \"other_hand\"".into()),
            }
            if *pause > 0 {
                parts.push(format!("pause = {}", millis(*pause)?));
            }
            format!("{{ {} }}", parts.join(", "))
        }
    })
}
