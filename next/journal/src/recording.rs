//! What is kept of what was typed.

use std::collections::VecDeque;
use std::fmt;

use keyrx_engine::{Key, Keymap, Micros};
use serde::{Deserialize, Serialize};

use crate::mask::{mask, Reveals};

/// One key event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Event {
    pub at: Micros,
    /// Index into [`Recording::keyboards`].
    pub keyboard: u16,
    pub key: Key,
    pub press: bool,
}

/// Typing that can be replayed. Times count from the first event; there is no
/// date in it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Recording {
    /// The names each keyboard is known by.
    pub keyboards: Vec<Vec<String>>,
    pub events: Vec<Event>,
    /// Keys were replaced by numbers.
    pub masked: bool,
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

#[derive(Serialize, Deserialize)]
struct Header {
    keyrx_recording: u32,
    masked: bool,
    keyboards: Vec<Vec<String>>,
}

/// `[microseconds, keyboard, "Key", 1 = down]`
#[derive(Serialize, Deserialize)]
struct Line(Micros, u16, String, u8);

fn key_name(key: Key) -> String {
    match key.name() {
        Some(name) => name.to_owned(),
        None => format!("#{}", key.0.wrapping_sub(Key::FIRST_MASKED)),
    }
}

fn key_from(name: &str) -> Option<Key> {
    match name.strip_prefix('#') {
        Some(number) => {
            let number: u16 = number.parse().ok()?;
            Some(Key(Key::FIRST_MASKED.checked_add(number)?))
        }
        None => Key::from_name(name),
    }
}

impl Recording {
    /// The file form: a header line, then one line per event.
    ///
    /// # Errors
    ///
    /// When the names cannot be written as JSON.
    pub fn to_text(&self) -> serde_json::Result<String> {
        let mut text = serde_json::to_string(&Header {
            keyrx_recording: 1,
            masked: self.masked,
            keyboards: self.keyboards.clone(),
        })?;
        for e in &self.events {
            let line = Line(e.at, e.keyboard, key_name(e.key), u8::from(e.press));
            text.push('\n');
            text.push_str(&serde_json::to_string(&line)?);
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
        let header: Header = serde_json::from_str(first).map_err(|e| bad(1, e.to_string()))?;
        if header.keyrx_recording != 1 {
            return Err(bad(1, "made by a newer version".into()));
        }
        let mut events: Vec<Event> = Vec::new();
        for (index, line) in lines.filter(|(_, l)| !l.trim().is_empty()) {
            let bad = |message: String| bad(index + 1, message);
            let Line(at, keyboard, key, press) =
                serde_json::from_str(line).map_err(|e| bad(e.to_string()))?;
            if usize::from(keyboard) >= header.keyboards.len() {
                return Err(bad(format!("there is no keyboard {keyboard}")));
            }
            if events.last().is_some_and(|last| last.at > at) {
                return Err(bad("earlier than the line before".into()));
            }
            let key = key_from(&key).ok_or_else(|| bad(format!("there is no key \"{key}\"")))?;
            events.push(Event {
                at,
                keyboard,
                key,
                press: press != 0,
            });
        }
        Ok(Self {
            keyboards: header.keyboards,
            events,
            masked: header.masked,
        })
    }
}

/// Keeps the latest typing in memory. It is off until [`Recorder::start`], and
/// it has no way to write a file: a caller gets a [`Recording`] by asking.
#[derive(Debug, Default)]
pub struct Recorder {
    running: Option<Limits>,
    keyboards: Vec<Vec<String>>,
    events: VecDeque<Event>,
}

/// How much a [`Recorder`] keeps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Limits {
    events: usize,
    age: Micros,
}

impl Recorder {
    /// Starts to keep at most `events` events no older than `age`.
    pub fn start(&mut self, events: usize, age: Micros) {
        self.running = Some(Limits { events, age });
    }

    /// Stops and forgets everything.
    pub fn stop(&mut self) {
        self.running = None;
        self.events.clear();
    }

    /// Forgets what was typed and goes on: for a password field, a locked
    /// screen, or a user who asks.
    pub fn forget(&mut self) {
        self.events.clear();
    }

    /// Adds a keyboard, in the order they are attached to the engine.
    pub fn attach(&mut self, names: Vec<String>) {
        self.keyboards.push(names);
    }

    pub fn see(&mut self, event: Event) {
        let Some(limits) = self.running else { return };
        self.events.push_back(event);
        self.expire(event.at, limits);
    }

    /// Drops what is too old. The host calls this when nothing is typed, too.
    pub fn passes(&mut self, now: Micros) {
        if let Some(limits) = self.running {
            self.expire(now, limits);
        }
    }

    fn expire(&mut self, now: Micros, limits: Limits) {
        let old = |e: &Event| e.at.saturating_add(limits.age) < now;
        while self.events.len() > limits.events || self.events.front().is_some_and(old) {
            self.events.pop_front();
        }
    }

    /// What was just typed, masked for `keymap` unless `reveals` says not to.
    #[must_use]
    pub fn take(&self, keymap: &Keymap, reveals: Reveals) -> Recording {
        let first = self.events.front().map_or(0, |e| e.at);
        let events = self.events.iter().map(|e| Event {
            at: e.at - first,
            ..*e
        });
        let recording = Recording {
            keyboards: self.keyboards.clone(),
            events: events.collect(),
            masked: false,
        };
        match reveals {
            Reveals::AllKeys => recording,
            Reveals::DecidingKeys => mask(&recording, keymap),
        }
    }
}
