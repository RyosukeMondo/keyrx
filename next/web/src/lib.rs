//! The engine in a web page: the same code that handles the real keyboard, so
//! trying a key here shows what it will do.
//!
//! Structured results are JSON text. Times are microseconds.

use std::sync::Arc;

use keyrx_engine::{DeviceId, Emit, Engine, Key, Keymap, Micros, Silent, KEY_NAMES};
use keyrx_journal::{explain, mask, replay_until, Event, Language, Recording};
use wasm_bindgen::prelude::wasm_bindgen;

/// One keyboard with one configuration, and what was typed on it.
#[wasm_bindgen]
pub struct Lab {
    keymap: Arc<Keymap>,
    engine: Engine,
    recording: Recording,
    /// The page's time at which the recording's time is 0.
    origin: Option<Micros>,
    /// The recording's time of the last call.
    now: Micros,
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
            origin: None,
            now: 0,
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
        let at = self.clock(at);
        self.recording.events.push(Event {
            at,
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
        let now = self.clock(now);
        self.engine.advance(now, &mut sent, &mut Silent);
        json(&sent)
    }

    /// When to call [`Lab::advance`] next, if at all.
    #[must_use]
    pub fn next_deadline(&self) -> Option<f64> {
        let origin = self.origin?;
        self.engine.next_deadline().map(|at| (origin + at) as f64)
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

    /// Replaces what was typed by a file; typing goes on after it from `now`.
    ///
    /// # Errors
    ///
    /// Where the file is wrong.
    pub fn load(&mut self, recording: &str, now: f64) -> Result<(), String> {
        self.recording = Recording::from_text(recording).map_err(|e| e.to_string())?;
        self.restart();
        let mut sent = Vec::new();
        for event in &self.recording.events {
            let device = DeviceId(event.keyboard);
            self.engine.key(
                event.at,
                device,
                event.key,
                event.press,
                &mut sent,
                &mut Silent,
            );
            self.now = event.at;
        }
        while let Some(due) = self.engine.next_deadline() {
            self.engine.advance(due, &mut sent, &mut Silent);
            self.now = due;
        }
        self.origin = Some(micros(now).saturating_sub(self.now));
        Ok(())
    }

    /// Forgets what was typed.
    pub fn forget(&mut self) {
        self.recording.events.clear();
        self.restart();
    }
}

impl Lab {
    /// Keyboards as they were plugged in, nothing pressed.
    fn restart(&mut self) {
        self.engine = Engine::new(Arc::clone(&self.keymap));
        for names in &self.recording.keyboards {
            self.engine.attach(names.clone());
        }
        self.origin = None;
        self.now = 0;
    }

    /// The page's time as the recording's, which never goes back.
    fn clock(&mut self, at: f64) -> Micros {
        let at = micros(at);
        let origin = *self.origin.get_or_insert(at);
        self.now = self.now.max(at.saturating_sub(origin));
        self.now
    }

    fn explained(&self, keymap: &Arc<Keymap>) -> Result<String, String> {
        let handled = replay_until(&self.recording, keymap, self.now);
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::Lab;

    const LAYOUT: &str = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n\
        Space = { tap = \"Space\", hold = \"LCtrl\" }\nCapsLock = { toggle = \"nav\" }\n\
        [[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nH = \"Left\"\n";

    #[test]
    fn typing_goes_on_after_a_change_of_configuration() {
        let mut lab = Lab::new(LAYOUT, "test", false).unwrap();
        lab.key(5_000_000.0, "CapsLock", true).unwrap();
        lab.key(5_050_000.0, "CapsLock", false).unwrap();
        let recording = lab.recording(false).unwrap();

        let mut next = Lab::new(LAYOUT, "test", false).unwrap();
        next.load(&recording, 9_000_000.0).unwrap();
        assert_eq!(next.layers_on(), r#"["nav"]"#);
        assert_eq!(
            next.key(9_000_500.0, "H", true).unwrap(),
            r#"[["Left",true]]"#
        );
        next.key(9_100_000.0, "H", false).unwrap();
        next.key(9_200_000.0, "Space", true).unwrap();
        assert_eq!(next.next_deadline(), Some(9_400_000.0));

        let text = next.recording(false).unwrap();
        let times = text.lines().skip(1).map(|line| {
            let first = line.trim_start_matches('[').split(',').next().unwrap();
            first.parse::<u64>().unwrap()
        });
        assert!(times.is_sorted(), "{text}");
    }
}
