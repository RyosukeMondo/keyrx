//! What is kept of what was typed.

use std::fmt;
use std::sync::Arc;

use keyrx_engine::{DeviceId, Emit, Engine, Hand, Key, Keymap, Micros, Observer};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Something that went into the engine.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Event {
    pub at: Micros,
    pub what: What,
}

/// What happened. `keyboard` is an index into [`Recording::keyboards`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum What {
    Key {
        keyboard: u16,
        key: Key,
        press: bool,
    },
    /// The computer's input method was switched.
    InputMethod(InputMethod),
    /// Another application came to the front: its names, or no name if there is
    /// none. `None`: from now on it is unknown.
    App(Option<Vec<String>>),
    /// The keyboard went away, with everything it held.
    Unplugged { keyboard: u16 },
}

/// The state of the computer's input method, which rules can ask for.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct InputMethod {
    pub on: bool,
    pub language: String,
}

/// Typing that can be replayed. Times count from the first event; there is no
/// date in it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Recording {
    /// The names each keyboard is known by.
    pub keyboards: Vec<Vec<String>>,
    pub start: Start,
    pub events: Vec<Event>,
    /// Keys were replaced by numbers, and names by patterns.
    pub masked: bool,
}

/// How things were when a recording begins.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Start {
    /// Layers that were switched on.
    pub layers: Vec<String>,
    pub input_method: InputMethod,
    /// The names of the application in front; `None` if it is unknown.
    pub app: Option<Vec<String>>,
    /// A key was down or waiting. What it did is unknown, so explanations can
    /// be wrong until it was released.
    pub in_the_middle: bool,
}

/// Why a file is not a recording.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BadRecording {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for BadRecording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for BadRecording {}

#[derive(Deserialize)]
struct Version {
    keyrx_recording: u32,
}

#[derive(Serialize, Deserialize)]
struct Header {
    keyrx_recording: u32,
    masked: bool,
    keyboards: Vec<Vec<String>>,
    #[serde(default)]
    start: Start,
}

/// Later times cannot be counted exactly by a web page; nobody types for 285
/// years.
const LATEST: Micros = 1 << 53;

const INPUT_METHOD: &str = "input method";
const UNPLUGGED: &str = "unplugged";
const APP: &str = "app";

/// 2: the application in front. 3: whether it is known.
const VERSION: u32 = 3;

fn key_name(key: Key) -> String {
    match key.name() {
        Some(name) => name.to_owned(),
        None => {
            let hand = match key.masked_hand() {
                Some(Hand::Left) => "L",
                Some(Hand::Right) => "R",
                _ => "",
            };
            format!("#{hand}{}", key.masked_number())
        }
    }
}

fn key_from(name: &str) -> Option<Key> {
    match name.strip_prefix('#') {
        Some(number) => {
            let hands = [("L", Hand::Left), ("R", Hand::Right), ("", Hand::Either)];
            let (number, hand) = hands
                .into_iter()
                .find_map(|(letter, hand)| Some((number.strip_prefix(letter)?, hand)))?;
            let key = Key::masked(number.parse().ok()?, hand);
            (key.masked_number().to_string() == number).then_some(key)
        }
        None => Key::from_name(name),
    }
}

fn read<T: DeserializeOwned>(line: Value) -> Result<T, String> {
    serde_json::from_value(line).map_err(|e| e.to_string())
}

impl Event {
    /// Gives it to `engine`, like the host did.
    pub fn apply<O: Observer>(&self, engine: &mut Engine, out: &mut Vec<Emit>, observer: &mut O) {
        match &self.what {
            What::Key {
                keyboard,
                key,
                press,
            } => engine.key(self.at, DeviceId(*keyboard), *key, *press, out, observer),
            What::InputMethod(InputMethod { on, language }) => {
                engine.set_ime(self.at, *on, language, out, observer);
            }
            What::App(names) => engine.set_app(self.at, names.as_deref(), out, observer),
            What::Unplugged { keyboard } => {
                engine.detach(self.at, DeviceId(*keyboard), out, observer);
            }
        }
    }

    fn keyboard(&self) -> Option<u16> {
        match self.what {
            What::Key { keyboard, .. } | What::Unplugged { keyboard } => Some(keyboard),
            What::InputMethod(_) | What::App(_) => None,
        }
    }

    /// - `[microseconds, keyboard, "Key", 1 = down]`
    /// - `[microseconds, "input method", "language", 1 = on]`
    /// - `[microseconds, "app", ["name", ...]]`, or `null` for the names
    /// - `[microseconds, keyboard, "unplugged"]`
    fn to_line(&self) -> Value {
        let at = self.at;
        match &self.what {
            What::Key {
                keyboard,
                key,
                press,
            } => serde_json::json!([at, keyboard, key_name(*key), u8::from(*press)]),
            What::InputMethod(InputMethod { on, language }) => {
                serde_json::json!([at, INPUT_METHOD, language, u8::from(*on)])
            }
            What::App(names) => serde_json::json!([at, APP, names]),
            What::Unplugged { keyboard } => serde_json::json!([at, keyboard, UNPLUGGED]),
        }
    }

    fn from_line(line: &str) -> Result<Self, String> {
        let line: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let parts = line.as_array().map_or(0, Vec::len);
        if line.get(1).and_then(Value::as_str) == Some(APP) {
            let (at, _, names): (_, String, _) = read(line)?;
            let what = What::App(names);
            return Ok(Self { at, what });
        }
        if line.get(1).is_some_and(Value::is_string) {
            let (at, word, language, on): (_, String, _, u8) = read(line)?;
            if word != INPUT_METHOD {
                return Err(format!("expected a keyboard number, not \"{word}\""));
            }
            let on = on != 0;
            let what = What::InputMethod(InputMethod { on, language });
            return Ok(Self { at, what });
        }
        if parts == 3 {
            let (at, keyboard, word): (_, _, String) = read(line)?;
            if word != UNPLUGGED {
                return Err(format!("\"{word}\" needs 1 for down or 0 for up"));
            }
            let what = What::Unplugged { keyboard };
            return Ok(Self { at, what });
        }
        let (at, keyboard, key, press): (_, _, String, u8) = read(line)?;
        let what = What::Key {
            keyboard,
            key: key_from(&key).ok_or_else(|| format!("there is no key \"{key}\""))?,
            press: press != 0,
        };
        Ok(Self { at, what })
    }
}

impl Recording {
    /// An engine in the state the recording begins with.
    #[must_use]
    pub fn engine(&self, keymap: &Arc<Keymap>) -> Engine {
        let mut engine = Engine::new(Arc::clone(keymap));
        for names in &self.keyboards {
            engine.attach(names.clone());
        }
        let InputMethod { on, language } = &self.start.input_method;
        let silent = &mut keyrx_engine::Silent;
        engine.set_ime(0, *on, language, &mut Vec::new(), silent);
        engine.set_app(0, self.start.app.as_deref(), &mut Vec::new(), silent);
        for (id, layer) in (0..).zip(&keymap.layers) {
            if self.start.layers.contains(layer) {
                engine.begin_with(keyrx_engine::LayerId(id));
            }
        }
        engine
    }

    /// Layers that were on at the start and that `keymap` does not have.
    #[must_use]
    pub fn unknown_layers(&self, keymap: &Keymap) -> Vec<&str> {
        let layers = self.start.layers.iter().map(String::as_str);
        let known = |name: &&str| keymap.layers.iter().any(|l| l == name);
        layers.filter(|name| !known(name)).collect()
    }

    /// The file form: a header line, then one line per event.
    ///
    /// # Errors
    ///
    /// When the names cannot be written as JSON.
    pub fn to_text(&self) -> serde_json::Result<String> {
        let mut text = serde_json::to_string(&Header {
            keyrx_recording: VERSION,
            masked: self.masked,
            keyboards: self.keyboards.clone(),
            start: self.start.clone(),
        })?;
        for event in &self.events {
            text.push('\n');
            text.push_str(&serde_json::to_string(&event.to_line())?);
        }
        text.push('\n');
        Ok(text)
    }

    /// Reads the file form.
    ///
    /// # Errors
    ///
    /// The first line that is wrong.
    pub fn from_text(text: &str) -> Result<Self, BadRecording> {
        let bad = |line: usize, message: String| BadRecording { line, message };
        let mut lines = text.lines().enumerate();
        let (_, first) = lines.next().unwrap_or_default();
        // The version first: the rest of the line can differ.
        let Version {
            keyrx_recording: version,
        } = serde_json::from_str(first).map_err(|e| bad(1, e.to_string()))?;
        if version != VERSION {
            let than = if version < VERSION {
                "an older"
            } else {
                "a newer"
            };
            let text = format!(
                "made by {than} version of keyrx (format {version}, this one reads {VERSION}); \
                 record it again"
            );
            return Err(bad(1, text));
        }
        let header: Header = serde_json::from_str(first).map_err(|e| bad(1, e.to_string()))?;
        if header.keyboards.is_empty() {
            return Err(bad(1, "there is no keyboard in it".into()));
        }
        let mut events: Vec<Event> = Vec::new();
        for (index, line) in lines.filter(|(_, l)| !l.trim().is_empty()) {
            let bad = |message: String| bad(index + 1, message);
            let event = Event::from_line(line).map_err(bad)?;
            let keyboards = header.keyboards.len();
            if let Some(k) = event.keyboard().filter(|&k| usize::from(k) >= keyboards) {
                return Err(bad(format!("there is no keyboard {k}")));
            }
            if events.last().is_some_and(|last| last.at > event.at) {
                return Err(bad("earlier than the line before".into()));
            }
            if event.at > LATEST {
                return Err(bad("the time is too large".into()));
            }
            events.push(event);
        }
        Ok(Self {
            keyboards: header.keyboards,
            start: header.start,
            events,
            masked: header.masked,
        })
    }
}
