//! The recording of the demo page: the recorder of the service, with the same
//! limits, so that a page forgets when the service would.

use std::sync::Arc;

use keyrx_engine::{Engine, Key, Micros, Silent};
use keyrx_journal::{Event, Recorder, Recording, Reveals, What};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::files::shaped;

/// As in `next/host/src/memory.rs`; a test compares them.
pub(crate) const MOST: usize = 4_000;
pub(crate) const AGE: Micros = 120_000_000;

/// Keeps the latest typing on one keyboard. Times are those of the page.
#[wasm_bindgen]
pub struct Keeper(Recorder);

#[wasm_bindgen]
impl Keeper {
    /// Starts to keep what is typed on the keyboard called `name`.
    ///
    /// # Errors
    ///
    /// When `keymap` is not a keymap in JSON.
    pub fn start(keymap: &str, name: &str, now: f64) -> Result<Keeper, String> {
        let mut engine = Engine::new(Arc::new(shaped(keymap)?));
        engine.attach(vec![name.to_owned()]);
        engine.advance(time(now), &mut Vec::new(), &mut Silent);
        let mut recorder = Recorder::default();
        recorder.start(&engine, MOST, AGE);
        Ok(Self(recorder))
    }

    /// # Errors
    ///
    /// When there is no key called `name`.
    pub fn key(&mut self, at: f64, name: &str, press: bool) -> Result<(), String> {
        let key = Key::from_name(name).ok_or_else(|| format!("there is no key \"{name}\""))?;
        let (at, keyboard) = (time(at), 0);
        let what = What::Key {
            keyboard,
            key,
            press,
        };
        self.0.see(Event { at, what });
        Ok(())
    }

    /// Time passes: what is too old is forgotten.
    pub fn passes(&mut self, now: f64) {
        self.0.passes(time(now));
    }

    /// How many keys are kept.
    #[must_use]
    pub fn count(&self) -> usize {
        let events = self.take(false).events;
        let pressed = |e: &&Event| matches!(e.what, What::Key { press: true, .. });
        events.iter().filter(pressed).count()
    }

    #[must_use]
    pub fn in_the_middle(&self) -> bool {
        self.take(false).start.in_the_middle
    }

    /// What is kept, as a file; `masked` as in `Lab::recording`.
    ///
    /// # Errors
    ///
    /// When it cannot be written.
    pub fn recording(&self, masked: bool) -> Result<String, String> {
        self.take(masked).to_text().map_err(|e| e.to_string())
    }
}

impl Keeper {
    fn take(&self, masked: bool) -> Recording {
        self.0.take(if masked {
            Reveals::DecidingKeys
        } else {
            Reveals::AllKeys
        })
    }
}

fn time(at: f64) -> Micros {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        at.clamp(0.0, 9e15) as Micros
    }
}
