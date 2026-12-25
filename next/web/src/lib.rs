//! The engine in a web page: the same code that handles the real keyboard, so
//! trying a key here shows what it will do.
//!
//! Structured results are JSON text. Times are microseconds.

#[cfg(feature = "scripts")]
pub mod script;
pub mod shape;

use std::sync::Arc;

use keyrx_engine::{Emit, Engine, Key, Keymap, Micros, Silent, KEY_NAMES};
use keyrx_journal::{explain, mask, replay_until, telling_keys, Event, Language, Recording, What};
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

/// A file as a keymap in JSON, see `shape.rs`.
///
/// # Errors
///
/// The problems in `config`, like [`problems`].
#[wasm_bindgen]
pub fn keymap_of(config: &str) -> Result<String, String> {
    let keymap = read(config)?;
    serde_json::to_string(&shape::from_keymap(&keymap)).map_err(|e| e.to_string())
}

fn shaped(keymap: &str) -> Result<Keymap, String> {
    let shape = serde_json::from_str(keymap).map_err(|e| e.to_string())?;
    shape::to_keymap(&shape)
}

/// A keymap in JSON as a file.
///
/// # Errors
///
/// When a file cannot say it.
#[wasm_bindgen]
pub fn text_of(keymap: &str) -> Result<String, String> {
    keyrx_config::write(&shaped(keymap)?).map_err(|e| e.to_string())
}

/// `[{ "line", "message" }]`: what is allowed in `config` but odd.
///
/// # Errors
///
/// The problems in `config`, like [`problems`].
#[wasm_bindgen]
pub fn notes(config: &str) -> Result<String, String> {
    let notes = keyrx_config::notes(&read(config)?);
    let list = notes
        .iter()
        .map(|p| serde_json::json!({ "line": p.line, "message": p.message }));
    Ok(serde_json::Value::Array(list.collect()).to_string())
}

/// Every value of `do` in a keymap in JSON, so that a screen can check that it
/// has words for each.
#[wasm_bindgen]
#[must_use]
pub fn action_kinds() -> String {
    serde_json::Value::Array(shape::KINDS.iter().map(|&k| k.into()).collect()).to_string()
}

/// Keys that can type something and stay readable in a masked recording.
///
/// # Errors
///
/// When `keymap` is not a keymap in JSON.
#[wasm_bindgen]
pub fn readable_keys(keymap: &str) -> Result<String, String> {
    let keys = telling_keys(&shaped(keymap)?);
    let names = keys.iter().filter_map(|k| k.name()).map(Into::into);
    Ok(serde_json::Value::Array(names.collect()).to_string())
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
        let what = What::App(names.into_iter().collect());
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
            event.apply(&mut self.engine, &mut sent, &mut Silent);
            self.now = event.at;
        }
        while let Some(due) = self.engine.next_deadline() {
            self.engine.advance(due, &mut sent, &mut Silent);
            self.now = due;
        }
        self.origin = Some(micros(now) - signed(self.now));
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

    fn explained(&self, keymap: &Arc<Keymap>) -> Result<String, String> {
        let handled = replay_until(&self.recording, keymap, self.now);
        let cards = explain(&self.recording, &handled, keymap, self.language);
        serde_json::to_string(&cards).map_err(|e| e.to_string())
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
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::{action_kinds, keymap_of, readable_keys, shape, text_of, Lab};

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

    #[test]
    fn a_recording_can_be_longer_than_the_page_is_open() {
        let head = r#"{"keyrx_recording":2,"masked":true,"keyboards":[["k"]]}"#;
        let old = format!("{head}\n[0,0,\"#0\",1]\n[60000000,0,\"#0\",0]\n");
        let mut lab = Lab::new(LAYOUT, "test", false).unwrap();
        lab.load(&old, 5_000_000.0).unwrap();
        lab.key(5_000_000.0, "Space", true).unwrap();
        assert_eq!(lab.next_deadline(), Some(5_200_000.0));
        assert_eq!(lab.advance(5_200_000.0), r#"[["LCtrl",true]]"#);
        // Now it names keys.
        let text = lab.recording(false).unwrap();
        assert!(text.contains(r#""masked":false"#), "{text}");
    }

    const EVERYTHING: &str = "version = 1\n[[keyboard]]\nmatch = \"HHKB*\"\nchord_within = 70\n[keyboard.hands]\nleft = [\"Y\"]\neither = [\"B\"]\n[keyboard.keys]\n\
        A = \"LCtrl+C\"\nB = { type = [\"A\", \"A\"] }\nC = { layer = \"x\" }\n\
        D = { toggle = \"y\" }\nE = { hold = \"LCtrl\", after = 150, typing = \"ignored\" }\n\
        F = { tap = \"F\", hold_layer = \"x\" }\nG = { once = \"LShift\", within = 900, after = 300 }\n\
        I = { tap = \"I\", hold = \"LAlt\", typing = \"other_hand\", pause = 120 }\n\
        \"J+K\" = \"Escape\"\n\
        [[keyboard.when]]\nlayer = [\"x\", \"!y\"]\nime = true\nlanguage = [\"ja\", \"!en\"]\n\
        device = \"*7\"\napp = [\"code*\", \"!*private*\"]\n[keyboard.when.keys]\nH = \"Left\"\n";

    #[test]
    fn a_screen_gets_and_gives_back_every_kind_of_rule() {
        let json = keymap_of(EVERYTHING).unwrap();
        let text = text_of(&json).unwrap();
        let again = keymap_of(&text).unwrap();
        let without_lines = |json: &str| {
            let mut shape: shape::KeymapShape = serde_json::from_str(json).unwrap();
            let rules = shape.keyboards.iter_mut().flat_map(|b| &mut b.rules);
            rules.for_each(|r| r.line = 0);
            shape
        };
        assert_eq!(without_lines(&json), without_lines(&again));
        let block = without_lines(&json).keyboards.remove(0);
        assert_eq!((block.chord_within, block.hands.len()), (70, 2));
        for kind in serde_json::from_str::<Vec<String>>(&action_kinds()).unwrap() {
            assert!(json.contains(&format!("\"do\":\"{kind}\"")), "{kind}");
        }
    }

    #[test]
    fn explanations_name_the_number_of_the_rule() {
        let json = keymap_of(LAYOUT).unwrap();
        let mut lab = Lab::of(&json, "test", false).unwrap();
        lab.key(0.0, "CapsLock", true).unwrap();
        lab.key(50_000.0, "CapsLock", false).unwrap();
        lab.key(90_000.0, "H", true).unwrap();
        let cards = lab.cards().unwrap();
        assert!(cards.contains("[line 3]"), "{cards}");
        assert_eq!(readable_keys(&json).unwrap(), r#"["Space"]"#);
    }

    /// A panic would end the engine of the page for good.
    #[test]
    fn a_typo_is_a_problem_with_its_line() {
        let text = LAYOUT.replace("\", hold = \"LCtrl\"", "\" hold = ");
        assert_ne!(text, LAYOUT);
        let said = super::problems(&text);
        assert!(said.contains("\"line\":5"), "{said}");
        assert!(Lab::new(&text, "test", false).is_err());
    }
}
