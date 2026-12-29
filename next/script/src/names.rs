//! The names a script uses for keys, layers and conditions.

use keyrx_config::closest;
use keyrx_engine::{Key, LayerId, Modifier, Term, KEY_NAMES};

/// Other names for keys, as scripts have always known them.
pub const OTHER_NAMES: &[(&str, &str)] = &[
    ("LSFT", "LShift"),
    ("RSFT", "RShift"),
    ("LCTL", "LCtrl"),
    ("RCTL", "RCtrl"),
    ("LALT", "LAlt"),
    ("RALT", "RAlt"),
    ("LGUI", "LMeta"),
    ("RGUI", "RMeta"),
    ("Esc", "Escape"),
    ("ESC", "Escape"),
    ("Return", "Enter"),
    ("ENT", "Enter"),
    ("BSPC", "Backspace"),
    ("TAB", "Tab"),
    ("SPC", "Space"),
    ("CAPS", "CapsLock"),
    ("NLCK", "NumLock"),
    ("SCRL", "ScrollLock"),
    ("PSCR", "PrintScreen"),
    ("PAUS", "Pause"),
    ("Ins", "Insert"),
    ("INS", "Insert"),
    ("Del", "Delete"),
    ("DEL", "Delete"),
    ("HOME", "Home"),
    ("END", "End"),
    ("PGUP", "PageUp"),
    ("PGDN", "PageDown"),
    ("LEFT", "Left"),
    ("RGHT", "Right"),
    ("UP", "Up"),
    ("DOWN", "Down"),
    ("LBRC", "LeftBracket"),
    ("RBRC", "RightBracket"),
    ("BSLS", "Backslash"),
    ("SCLN", "Semicolon"),
    ("QUOT", "Quote"),
    ("COMM", "Comma"),
    ("DOT", "Period"),
    ("SLSH", "Slash"),
    ("GRV", "Grave"),
    ("MINS", "Minus"),
    ("EQL", "Equal"),
    // The key left of 1 on a Japanese keyboard reports the same as Grave.
    ("Zenkaku", "Grave"),
    ("全角", "Grave"),
    ("半角", "Grave"),
    ("Hankaku", "Grave"),
    ("ZenkakuHankaku", "Grave"),
    // The key between the space bar and Alt there does both.
    ("Katakana", "KatakanaHiragana"),
    ("カタカナ", "KatakanaHiragana"),
    ("カタカナひらがな", "KatakanaHiragana"),
    ("ひらがな", "Hiragana"),
    ("変換", "Henkan"),
    ("Convert", "Henkan"),
    ("無変換", "Muhenkan"),
    ("NonConvert", "Muhenkan"),
    ("円", "Yen"),
    ("¥", "Yen"),
    ("ろ", "Ro"),
    ("Hangul", "Hangeul"),
    ("한글", "Hangeul"),
    ("한자", "Hanja"),
    ("102nd", "Iso102nd"),
];

/// Locks come after the layers `MD_00` to `MD_FF` until the layers get their
/// final numbers.
const FIRST_LOCK: u16 = 0x100;
const LAST_ID: u16 = 0xFE;

/// What the layer with a number from [`target`] is called in a keymap.
pub fn layer_name(raw: LayerId) -> String {
    match raw.0.checked_sub(FIRST_LOCK) {
        None => format!("md_{:02x}", raw.0),
        Some(lock) => format!("lk_{lock:02x}"),
    }
}

/// How a script writes that layer.
pub fn layer_in_script(raw: LayerId) -> String {
    match raw.0.checked_sub(FIRST_LOCK) {
        None => format!("MD_{:02X}", raw.0),
        Some(lock) => format!("LK_{lock:02X}"),
    }
}

fn key(name: &str, prefix: &str) -> Result<Key, String> {
    let digit = |n: &&str| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit());
    let other = OTHER_NAMES.iter().find(|(other, _)| *other == name);
    let found = match other {
        Some((_, ours)) => Key::from_name(ours),
        None if digit(&name) => Key::from_name(&format!("Num{name}")),
        None => Key::from_name(name),
    };
    found.ok_or_else(|| {
        let names = KEY_NAMES.iter().map(|&(_, n)| n);
        match closest(short(name), names) {
            Some(near) => format!(
                "there is no key \"{prefix}{}\"; did you mean \"{prefix}{near}\"?",
                short(name)
            ),
            None => format!("there is no key \"{prefix}{}\"", short(name)),
        }
    })
}

/// Enough of `text` for a message.
pub fn short(text: &str) -> &str {
    let end = text.char_indices().nth(60).map_or(text.len(), |(at, _)| at);
    text.get(..end).unwrap_or(text)
}

/// A key that is pressed: `CapsLock`, or `VK_CapsLock`.
pub fn pressed(text: &str) -> Result<Key, String> {
    if text.starts_with("MD_") || text.starts_with("LK_") {
        return Err(format!(
            "\"{}\" is a layer, not a key to press; name the key first, such as \"CapsLock\"",
            short(text)
        ));
    }
    match text.strip_prefix("VK_") {
        Some(name) => key(name, "VK_"),
        None => key(text, ""),
    }
}

/// A key that is sent: always with `VK_`.
pub fn sent(text: &str) -> Result<Key, String> {
    match text.strip_prefix("VK_") {
        Some(name) => key(name, "VK_"),
        None if key(text, "").is_ok() => {
            let text = short(text);
            Err(format!(
                "write \"VK_{text}\" for a key to send, not \"{text}\""
            ))
        }
        None => Err(format!(
            "\"{}\" is not a key to send; those begin with VK_, such as \"VK_Escape\"",
            short(text)
        )),
    }
}

/// What the second name in a rule stands for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Key(Key),
    /// `MD_xx`: on while the key is down.
    Layer(LayerId),
    /// `LK_xx`: switched on and off.
    Lock(LayerId),
}

pub fn target(text: &str) -> Result<Target, String> {
    if let Some(id) = text.strip_prefix("MD_") {
        return number(text, id).map(|n| Target::Layer(LayerId(n)));
    }
    if let Some(id) = text.strip_prefix("LK_") {
        return number(text, id).map(|n| Target::Lock(LayerId(FIRST_LOCK + n)));
    }
    if text.starts_with("VK_") || key(text, "").is_ok() {
        return sent(text).map(Target::Key);
    }
    Err(format!(
        "\"{}\" is not something a key can do; write VK_ and a key (\"VK_Escape\"), a layer \
         from \"MD_00\" to \"MD_FE\", or a lock from \"LK_00\" to \"LK_FE\"",
        short(text)
    ))
}

fn number(text: &str, id: &str) -> Result<u16, String> {
    let kind = if text.starts_with("MD_") { "MD" } else { "LK" };
    if kind == "MD" && Key::from_name(id).is_some_and(Key::is_modifier) {
        return Err(format!(
            "\"{text}\" does not exist; write \"VK_{id}\" for the key, or a layer from \"MD_00\" \
             to \"MD_FE\""
        ));
    }
    u16::from_str_radix(id, 16)
        .ok()
        .filter(|n| *n <= LAST_ID)
        .ok_or_else(|| {
            format!(
                "\"{}\" does not exist; after {kind}_ comes a number from 00 to FE (hexadecimal)",
                short(text)
            )
        })
}

/// One condition: `MD_00`, `LK_00`, `IME`, `LANG_ja`, `APP_code*` or `HELD_Shift`.
pub fn condition(text: &str, is: bool) -> Result<Term, String> {
    if text.starts_with("MD_") || text.starts_with("LK_") {
        return match target(text)? {
            Target::Layer(id) | Target::Lock(id) => Ok(Term::Layer(id, is)),
            Target::Key(_) => Err("a key is not a condition".into()),
        };
    }
    if text == "IME" {
        return Ok(Term::Ime(is));
    }
    if let Some(pattern) = text.strip_prefix("APP_") {
        return Ok(Term::App(vec![app(pattern)?.to_owned()], is));
    }
    if let Some(name) = text.strip_prefix("HELD_") {
        return held(name).map(|modifier| Term::Held(modifier, is));
    }
    match text.strip_prefix("LANG_") {
        Some(tag) if !tag.is_empty() => Ok(Term::Language(tag.to_lowercase(), is)),
        _ => Err(format!(
            "\"{}\" is not a condition; write a layer (\"MD_00\"), a lock (\"LK_00\"), \"IME\", \
             a language (\"LANG_ja\"), an application (\"APP_firefox*\"), or a modifier that is \
             held (\"HELD_Shift\")",
            short(text)
        )),
    }
}

fn held(name: &str) -> Result<Modifier, String> {
    let found = Modifier::NAMES.iter().find(|(_, known)| *known == name);
    found.map(|(modifier, _)| *modifier).ok_or_else(|| {
        let names = Modifier::NAMES.map(|(_, name)| format!("\"HELD_{name}\""));
        format!(
            "\"HELD_{}\" is not a condition; write one of {}",
            short(name),
            names.join(", ")
        )
    })
}

/// The name of an application, without the `!` that some places allow.
pub fn app(pattern: &str) -> Result<&str, String> {
    if pattern.is_empty() || pattern.starts_with('!') {
        return Err("an application needs a name here, such as \"firefox*\"".into());
    }
    Ok(pattern)
}
