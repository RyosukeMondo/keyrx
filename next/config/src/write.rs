//! Keymap to text.

use std::fmt::{self, Write as _};

use keyrx_engine::{
    Action, Block, Hand, Hold, Key, Keymap, LayerId, Micros, Rule, Term, Typing, NEVER,
    USUAL_CHORD_TIME,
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

pub fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}

/// Left of the `=`.
pub fn title(rule: &Rule) -> Written<String> {
    let names: Vec<_> = rule.keys().map(name).collect::<Written<_>>()?;
    let title = names.join("+");
    Ok(if rule.is_chord() {
        quoted(&title)
    } else {
        title
    })
}

pub fn write_block(out: &mut String, keymap: &Keymap, block: &Block) -> Written<()> {
    let _ = writeln!(out, "\n[[keyboard]]\nmatch = {}", quoted(&block.pattern));
    if block.chord_time() != USUAL_CHORD_TIME {
        let _ = writeln!(out, "chord_within = {}", millis(block.chord_time())?);
    }
    if block.exact_modifiers() {
        out.push_str("exact_modifiers = true\n");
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

pub fn write_terms(out: &mut String, keymap: &Keymap, when: &[Term]) -> Written<()> {
    let bang = |is: bool| if is { "" } else { "!" };
    let (mut layers, mut languages) = (Vec::new(), Vec::new());
    let (mut devices, mut apps, mut held) = (Vec::new(), Vec::new(), Vec::new());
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
            Term::Held(modifier, is) => {
                held.push(quoted(&format!("{}{}", bang(*is), modifier.name())));
            }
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
        ("held", held),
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

pub fn name(key: Key) -> Written<&'static str> {
    key.name().ok_or(WriteError::NoName(key))
}

pub fn millis(time: Micros) -> Written<u64> {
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

/// Right of the `=`.
pub fn action(keymap: &Keymap, action: &Action) -> Written<String> {
    if let Action::Keys(keys) = action {
        return Ok(quoted(&names(keys)?.join("+")));
    }
    if let Action::Unshifted(keys) = action {
        return Ok(quoted(&format!("!Shift+{}", names(keys)?.join("+"))));
    }
    let said = settings(keymap, action)?.into_iter().filter(|s| !s.usual);
    let parts: Vec<_> = said.map(|s| format!("{} = {}", s.name, s.value)).collect();
    Ok(format!("{{ {} }}", parts.join(", ")))
}

fn names(keys: &[Key]) -> Written<Vec<&'static str>> {
    keys.iter().map(|&k| name(k)).collect()
}

/// One setting between the braces of an action.
pub struct Setting {
    pub name: &'static str,
    pub value: String,
    /// It means the same if nothing is said.
    pub usual: bool,
}

/// What can stand between the braces of `action`; nothing for a combination,
/// which has none.
pub fn settings(keymap: &Keymap, action: &Action) -> Written<Vec<Setting>> {
    let said = |name, value| Setting {
        name,
        value,
        usual: false,
    };
    let time = |name, time: Micros, usual: u64| {
        let ms = millis(time)?;
        Ok(Setting {
            name,
            value: ms.to_string(),
            usual: ms == usual,
        })
    };
    let layer = |id: LayerId| Ok(quoted(layer(keymap, id)?));
    Ok(match action {
        Action::Keys(_) | Action::Unshifted(_) => Vec::new(),
        Action::Type(keys) => {
            let keys: Vec<_> = names(keys)?.into_iter().map(quoted).collect();
            vec![said("type", format!("[{}]", keys.join(", ")))]
        }
        Action::Layer(id) => vec![said("layer", layer(*id)?)],
        Action::Toggle(id) => vec![said("toggle", layer(*id)?)],
        Action::Once {
            modifier,
            timeout,
            limit,
        } => vec![
            said("once", quoted(name(*modifier)?)),
            time("within", *timeout, 0)?,
            time("after", *limit, DEFAULT_AFTER_MS)?,
        ],
        Action::TapHold {
            tap,
            hold,
            limit,
            typing,
            pause,
        } => {
            let mut all = Vec::new();
            if !tap.is_empty() {
                all.push(said("tap", quoted(&names(tap)?.join("+"))));
            }
            all.push(match hold {
                Hold::Key(key) => said("hold", quoted(name(*key)?)),
                Hold::Layer(id) => said("hold_layer", layer(*id)?),
            });
            all.push(if *limit == NEVER {
                said("after", quoted("never"))
            } else {
                time("after", *limit, DEFAULT_AFTER_MS)?
            });
            let word = match typing {
                Typing::Decides => "decides",
                Typing::AtOnce => "at_once",
                Typing::Ignored => "ignored",
                Typing::OtherHand => "other_hand",
            };
            all.push(Setting {
                name: "typing",
                value: quoted(word),
                usual: *typing == Typing::Decides,
            });
            all.push(time("pause", *pause, 0)?);
            all
        }
    })
}
