//! The engine in a web page: the same code that handles the real keyboard, so
//! trying a key here shows what it will do.
//!
//! Structured results are JSON text. Times are microseconds.

mod edit;
mod files;
mod inspector;
mod keeper;
#[cfg(feature = "scripts")]
pub mod script;
pub mod shape;

pub use edit::{apply, changes, edit, inverse, rebase, take_back};
pub use files::{
    action_kinds, fits, key_names, keymap_of, notes, problems, readable_keys, text_of,
};
use files::{read, shaped};
pub use inspector::Inspector;
pub use keeper::Keeper;

use std::sync::Arc;

use keyrx_engine::{Emit, Engine, Key, Keymap, Micros, Silent};
use keyrx_journal::facts::facts;
use keyrx_journal::{explain, mask, replay_until, Event, Language, Recording, What};
use wasm_bindgen::prelude::wasm_bindgen;

/// One keyboard with one configuration, and what was typed on it.
#[wasm_bindgen]
pub struct Lab {
    keymap: Arc<Keymap>,
    engine: Engine,
    recording: Recording,
    /// What the keyboard was called at first.
    names: Vec<Vec<String>>,
    /// The page's time at which the recording's time is 0: before the page was
    /// opened if a long recording was loaded.
    origin: Option<i64>,
    /// The recording's time of the last call.
    now: Micros,
    language: Language,
}

fn json(sent: &[Emit]) -> String {
    let list = sent
        .iter()
        .map(|e| serde_json::json!([e.key.name(), e.press]));
    serde_json::Value::Array(list.collect()).to_string()
}

#[wasm_bindgen]
impl Lab {
    /// Like [`Lab::new`], with a keymap in JSON. The lines in the explanations
    /// are then the numbers of the rules, counted from 1.
    ///
    /// # Errors
    ///
    /// When `keymap` is not a keymap in JSON.
    pub fn of(keymap: &str, keyboard: &str, japanese: bool) -> Result<Lab, String> {
        Ok(Self::with(shaped(keymap)?, keyboard, japanese))
    }

    /// The same typing with another keymap in JSON.
    ///
    /// # Errors
    ///
    /// When `keymap` is not a keymap in JSON.
    pub fn cards_of(&self, keymap: &str) -> Result<String, String> {
        self.explained(&Arc::new(shaped(keymap)?))
    }

    /// Starts with `config` for a keyboard called `keyboard`.
    ///
    /// # Errors
    ///
    /// The problems in `config`, like [`problems`].
    #[wasm_bindgen(constructor)]
    pub fn new(config: &str, keyboard: &str, japanese: bool) -> Result<Lab, String> {
        Ok(Self::with(read(config)?, keyboard, japanese))
    }

    /// Presses or releases a key; returns `[["Left", true], ...]`.
    ///
    /// # Errors
    ///
    /// When there is no key called `name`.
    pub fn key(&mut self, at: f64, name: &str, press: bool) -> Result<String, String> {
        let key = Key::from_name(name).ok_or_else(|| format!("there is no key \"{name}\""))?;
        let at = self.clock(at);
        let what = What::Key {
            keyboard: 0,
            key,
            press,
        };
        Ok(self.happens(Event { at, what }))
    }

    /// Another application is in front, called `name`; returns what was sent,
    /// like [`Lab::key`]. An empty name: unknown.
    pub fn app(&mut self, at: f64, name: &str) -> String {
        let at = self.clock(at);
        let names = (!name.is_empty()).then(|| name.to_owned());
        let what = What::App(names.map(|name| vec![name]));
        self.happens(Event { at, what })
    }

    /// Lets time pass; returns what was sent, like [`Lab::key`].
    pub fn advance(&mut self, now: f64) -> String {
        let mut sent = Vec::new();
        let now = self.clock(now);
        self.engine.advance(now, &mut sent, &mut Silent);
        json(&sent)
    }

    /// When to call [`Lab::advance`] next, if at all.
    #[must_use]
    pub fn next_deadline(&self) -> Option<f64> {
        let origin = self.origin?;
        let due = self.engine.next_deadline()?;
        Some((origin + signed(due)) as f64)
    }

    /// The layers that are on, as JSON.
    #[must_use]
    pub fn layers_on(&self) -> String {
        let ids = self.engine.layers_on();
        let names = ids.filter_map(|id| self.keymap.layers.get(usize::from(id.0)));
        serde_json::Value::Array(names.map(|n| n.as_str().into()).collect()).to_string()
    }

    /// Explains every key typed so far, as JSON cards. Each has `facts`, as in
    /// the answer to `why` in `docs/rebuild/21-linux-host.md`.
    ///
    /// # Errors
    ///
    /// When the result cannot be written as JSON.
    pub fn cards(&self) -> Result<String, String> {
        self.explained(&self.keymap)
    }

    /// The same typing with another configuration.
    ///
    /// # Errors
    ///
    /// The problems in `config`, like [`problems`].
    pub fn cards_with(&self, config: &str) -> Result<String, String> {
        self.explained(&Arc::new(read(config)?))
    }

    /// Everything that was sent so far, in order, like [`Lab::key`]: with it
    /// one sees which modifiers were down for a key.
    #[must_use]
    pub fn sent(&self) -> String {
        json(&self.sent_by(&self.keymap))
    }

    /// The same for another keymap in JSON.
    ///
    /// # Errors
    ///
    /// When `keymap` is not a keymap in JSON.
    pub fn sent_of(&self, keymap: &str) -> Result<String, String> {
        Ok(json(&self.sent_by(&Arc::new(shaped(keymap)?))))
    }

    /// What was typed, as a file. `masked` hides everything but the keys that
    /// decide something.
    ///
    /// # Errors
    ///
    /// When it cannot be written.
    pub fn recording(&self, masked: bool) -> Result<String, String> {
        let text = if masked {
            mask(&self.recording, &self.keymap).to_text()
        } else {
            self.recording.to_text()
        };
        text.map_err(|e| e.to_string())
    }

    /// Replaces what was typed by a file; typing goes on after it from `now`.
    ///
    /// # Errors
    ///
    /// Where the file is wrong.
    pub fn load(&mut self, recording: &str, now: f64) -> Result<(), String> {
        self.play(
            Recording::from_text(recording).map_err(|e| e.to_string())?,
            now,
        );
        Ok(())
    }

    /// Like [`Lab::load`], but as if it had been typed on this keyboard:
    /// `load` keeps the name in the file, and with it that keyboard's rules.
    ///
    /// # Errors
    ///
    /// Where the file is wrong.
    pub fn go_on(&mut self, recording: &str, now: f64) -> Result<(), String> {
        let typed = Recording::from_text(recording).map_err(|e| e.to_string())?;
        let keyboards = self.names.clone();
        self.play(Recording { keyboards, ..typed }, now);
        Ok(())
    }

    /// To look at a file as it was after `until` microseconds: a key that still
    /// waited then is not decided, as in the answer of the service to `why`.
    /// Nothing can be typed after it.
    ///
    /// # Errors
    ///
    /// Where the file is wrong.
    pub fn look_at(&mut self, recording: &str, until: f64) -> Result<(), String> {
        self.recording = Recording::from_text(recording).map_err(|e| e.to_string())?;
        self.restart();
        let last = self.recording.events.last().map_or(0, |e| e.at);
        self.now = last.max(u64::try_from(micros(until)).unwrap_or(0));
        Ok(())
    }

    /// Forgets what was typed and a file that was loaded.
    pub fn forget(&mut self) {
        self.recording = Recording {
            keyboards: self.names.clone(),
            ..Recording::default()
        };
        self.restart();
    }
}

impl Lab {
    /// Replaces what was typed; typing goes on after it from `now`.
    fn play(&mut self, recording: Recording, now: f64) {
        self.recording = recording;
        self.restart();
        let mut sent = Vec::new();
        for event in &self.recording.events {
            event.apply(&mut self.engine, &mut sent, &mut Silent);
            self.now = event.at;
        }
        while let Some(due) = self.engine.next_deadline() {
            self.engine.advance(due, &mut sent, &mut Silent);
            self.now = due;
        }
        self.origin = Some(micros(now) - signed(self.now));
    }

    /// Gives `event` to the engine and keeps it.
    fn happens(&mut self, event: Event) -> String {
        let mut sent = Vec::new();
        event.apply(&mut self.engine, &mut sent, &mut Silent);
        self.recording.events.push(event);
        self.recording.masked = false;
        json(&sent)
    }

    fn with(keymap: Keymap, keyboard: &str, japanese: bool) -> Self {
        let keymap = Arc::new(keymap);
        let recording = Recording {
            keyboards: vec![vec![keyboard.to_owned()]],
            ..Recording::default()
        };
        Self {
            engine: recording.engine(&keymap),
            keymap,
            names: recording.keyboards.clone(),
            recording,
            origin: None,
            now: 0,
            language: if japanese {
                Language::Japanese
            } else {
                Language::English
            },
        }
    }

    /// Goes back to where the recording begins.
    fn restart(&mut self) {
        self.engine = self.recording.engine(&self.keymap);
        self.origin = None;
        self.now = 0;
    }

    /// The page's time as the recording's, which never goes back.
    fn clock(&mut self, at: f64) -> Micros {
        let at = micros(at);
        let origin = *self.origin.get_or_insert(at);
        self.now = self.now.max(u64::try_from(at - origin).unwrap_or(0));
        self.now
    }

    fn sent_by(&self, keymap: &Arc<Keymap>) -> Vec<Emit> {
        let mut engine = self.recording.engine(keymap);
        let mut sent = Vec::new();
        for event in &self.recording.events {
            event.apply(&mut engine, &mut sent, &mut Silent);
        }
        engine.advance(self.now, &mut sent, &mut Silent);
        sent
    }

    fn explained(&self, keymap: &Arc<Keymap>) -> Result<String, String> {
        let handled = replay_until(&self.recording, keymap, self.now);
        let cards = explain(&self.recording, &handled, keymap, self.language);
        let facts = facts(&self.recording, &handled, keymap);
        let told = cards.iter().zip(facts).map(|(card, facts)| {
            let mut card = serde_json::to_value(card)?;
            if let serde_json::Value::Object(fields) = &mut card {
                fields.insert("facts".into(), facts.into());
            }
            Ok(card)
        });
        let told: Result<Vec<_>, serde_json::Error> = told.collect();
        serde_json::to_string(&told.map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }
}

/// A web page counts in fractions and never negative.
fn micros(at: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    {
        at.clamp(0.0, 9e15) as i64
    }
}

fn signed(at: Micros) -> i64 {
    i64::try_from(at).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests;
