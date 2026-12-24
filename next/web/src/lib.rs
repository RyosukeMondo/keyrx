//! The engine in a web page: the same code that handles the real keyboard, so
//! trying a key here shows what it will do.
//!
//! Structured results are JSON text. Times are microseconds.

use std::sync::Arc;

use keyrx_engine::{DeviceId, Emit, Engine, Key, Keymap, Micros, Silent, KEY_NAMES};
use keyrx_journal::{explain, mask, replay, Event, Language, Recording};
use wasm_bindgen::prelude::wasm_bindgen;

/// One keyboard with one configuration, and what was typed on it.
#[wasm_bindgen]
pub struct Lab {
    keymap: Arc<Keymap>,
    engine: Engine,
    recording: Recording,
    /// When the first key was pressed.
    start: Option<Micros>,
    language: Language,
}

fn read(config: &str) -> Result<Keymap, String> {
    keyrx_config::parse(config).map_err(|problems| {
        let list = problems
            .iter()
            .map(|p| serde_json::json!({ "line": p.line, "message": p.message }));
        serde_json::Value::Array(list.collect()).to_string()
    })
}

fn json(sent: &[Emit]) -> String {
    let list = sent
        .iter()
        .map(|e| serde_json::json!([e.key.name(), e.press]));
    serde_json::Value::Array(list.collect()).to_string()
}

/// Names of all keys, as JSON.
#[wasm_bindgen]
#[must_use]
pub fn key_names() -> String {
    let names = KEY_NAMES.iter().map(|&(_, name)| name.into());
    serde_json::Value::Array(names.collect()).to_string()
}

/// `[{ "line", "message" }]` for every problem in `config`; empty if it is good.
#[wasm_bindgen]
#[must_use]
pub fn problems(config: &str) -> String {
    read(config).err().unwrap_or_else(|| "[]".into())
}

#[wasm_bindgen]
impl Lab {
    /// Starts with `config` for a keyboard called `keyboard`.
    ///
    /// # Errors
    ///
    /// The problems in `config`, like [`problems`].
    #[wasm_bindgen(constructor)]
    pub fn new(config: &str, keyboard: &str, japanese: bool) -> Result<Lab, String> {
        let keymap = Arc::new(read(config)?);
        let names = vec![keyboard.to_owned()];
        let mut engine = Engine::new(Arc::clone(&keymap));
        engine.attach(names.clone());
        Ok(Self {
            keymap,
            engine,
            recording: Recording {
                keyboards: vec![names],
                ..Recording::default()
            },
            start: None,
            language: if japanese {
                Language::Japanese
            } else {
                Language::English
            },
        })
    }

    /// Presses or releases a key; returns `[["Left", true], ...]`.
    ///
    /// # Errors
    ///
    /// When there is no key called `name`.
    pub fn key(&mut self, at: f64, name: &str, press: bool) -> Result<String, String> {
        let key = Key::from_name(name).ok_or_else(|| format!("there is no key \"{name}\""))?;
        let at = micros(at);
        let start = *self.start.get_or_insert(at);
        self.recording.events.push(Event {
            at: at.saturating_sub(start),
            keyboard: 0,
            key,
            press,
        });
        let mut sent = Vec::new();
        self.engine
            .key(at, DeviceId(0), key, press, &mut sent, &mut Silent);
        Ok(json(&sent))
    }

    /// Lets time pass; returns what was sent, like [`Lab::key`].
    pub fn advance(&mut self, now: f64) -> String {
        let mut sent = Vec::new();
        self.engine.advance(micros(now), &mut sent, &mut Silent);
        json(&sent)
    }

    /// When to call [`Lab::advance`] next, if at all.
    #[must_use]
    pub fn next_deadline(&self) -> Option<f64> {
        self.engine.next_deadline().map(|at| at as f64)
    }

    /// The layers that are on, as JSON.
    #[must_use]
    pub fn layers_on(&self) -> String {
        let ids = self.engine.layers_on();
        let names = ids.filter_map(|id| self.keymap.layers.get(usize::from(id.0)));
        serde_json::Value::Array(names.map(|n| n.as_str().into()).collect()).to_string()
    }

    /// Explains every key typed so far, as JSON cards.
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

    /// Replaces what was typed by a file.
    ///
    /// # Errors
    ///
    /// Where the file is wrong.
    pub fn load(&mut self, recording: &str) -> Result<(), String> {
        self.recording = Recording::from_text(recording).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Forgets what was typed.
    pub fn forget(&mut self) {
        self.recording.events.clear();
        self.start = None;
    }
}

impl Lab {
    fn explained(&self, keymap: &Arc<Keymap>) -> Result<String, String> {
        let handled = replay(&self.recording, keymap);
        let cards = explain(&self.recording, &handled, keymap, self.language);
        serde_json::to_string(&cards).map_err(|e| e.to_string())
    }
}

/// A web page counts in fractions and never negative.
fn micros(at: f64) -> Micros {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        at.max(0.0) as Micros
    }
}
