//! Keeps the latest typing in memory.

use std::collections::VecDeque;

use keyrx_engine::{Engine, Micros, Silent};

use crate::mask::{mask, Reveals};
use crate::recording::{Event, InputMethod, Recording, Start, What};

/// Keeps the latest typing in memory. It is off until [`Recorder::start`], and
/// it has no way to write a file: a caller gets a [`Recording`] by asking.
///
/// What is forgotten still matters for what comes after it: a layer switched
/// on an hour ago is on. So the recorder keeps an engine that has handled
/// everything it forgot, and a recording begins with the layers and the input
/// method of that engine, at a moment when no key was down.
#[derive(Debug, Default)]
pub struct Recorder(Option<Running>);

#[derive(Debug)]
struct Running {
    /// The state just before the first of `events`.
    before: Engine,
    input_method: InputMethod,
    events: VecDeque<Event>,
    most: usize,
    age: Micros,
    /// The latest time the engine was told.
    now: Micros,
}

impl Recorder {
    /// Starts to keep at most `most` events no older than `age`. `engine` is
    /// the one that handles the keyboards, as it is now. After a change of
    /// configuration the host starts it again with the new engine.
    pub fn start(&mut self, engine: &Engine, most: usize, age: Micros) {
        let (on, language) = engine.ime();
        self.0 = Some(Running {
            before: engine.clone(),
            input_method: InputMethod {
                on,
                language: language.to_owned(),
            },
            events: VecDeque::new(),
            most,
            age,
            now: engine.now(),
        });
    }

    /// Stops and forgets everything.
    pub fn stop(&mut self) {
        self.0 = None;
    }

    /// Forgets what was typed and goes on: for a password field, a locked
    /// screen, or a user who asks.
    pub fn forget(&mut self) {
        if let Some(running) = &mut self.0 {
            while running.drop_first() {}
        }
    }

    /// A keyboard was attached to the engine.
    pub fn attach(&mut self, names: Vec<String>) {
        if let Some(running) = &mut self.0 {
            running.before.attach(names);
        }
    }

    /// Keeps `event`, which the engine got, too.
    pub fn see(&mut self, mut event: Event) {
        let Some(running) = &mut self.0 else { return };
        // The engine does not let time go back either.
        event.at = event.at.max(running.now);
        let now = event.at;
        running.events.push_back(event);
        running.passes(now);
    }

    /// Time passes: drops what is too old. The host calls this whenever it calls
    /// [`Engine::advance`], and now and then when nothing is typed.
    pub fn passes(&mut self, now: Micros) {
        if let Some(running) = &mut self.0 {
            running.passes(now);
        }
    }

    /// What was just typed, masked unless `reveals` says not to.
    #[must_use]
    pub fn take(&self, reveals: Reveals) -> Recording {
        let Some(running) = &self.0 else {
            return Recording::default();
        };
        let recording = running.recording();
        match reveals {
            Reveals::AllKeys => recording,
            Reveals::DecidingKeys => mask(&recording, running.before.keymap()),
        }
    }
}

impl Running {
    /// Forgets the first event but not what it did. `false` if there is none.
    fn drop_first(&mut self) -> bool {
        let Some(event) = self.events.pop_front() else {
            return false;
        };
        event.apply(&mut self.before, &mut Vec::new(), &mut Silent);
        if let What::InputMethod(input_method) = event.what {
            self.input_method = input_method;
        }
        true
    }

    fn passes(&mut self, now: Micros) {
        self.now = self.now.max(now);
        let now = self.now;
        let (most, age) = (self.most, self.age);
        let old = |e: &Event| e.at.saturating_add(age) < now;
        while self.events.len() > most || self.events.front().is_some_and(old) {
            self.drop_first();
        }
    }

    /// Everything since the first moment without a key down. Without such a
    /// moment (a key is stuck, say) everything there is, except releases of
    /// keys whose press is forgotten.
    fn recording(&self) -> Recording {
        let mut first = Self {
            before: self.before.clone(),
            input_method: self.input_method.clone(),
            events: self.events.clone(),
            ..*self
        };
        while let Some(at) = first.events.front().map(|e| e.at) {
            first.before.advance(at, &mut Vec::new(), &mut Silent);
            if first.before.at_rest() {
                return first.starting_here(false);
            }
            first.drop_first();
        }
        let mut all = self.starting_here(!self.before.at_rest());
        let mut down = Vec::new();
        all.events.retain(|event| match event.what {
            What::Key {
                keyboard,
                key,
                press: true,
            } => {
                down.push((keyboard, key));
                true
            }
            What::Key { keyboard, key, .. } => down.contains(&(keyboard, key)),
            _ => true,
        });
        all
    }

    fn starting_here(&self, in_the_middle: bool) -> Recording {
        let start = self.events.front().map_or(0, |e| e.at);
        let names = &self.before.keymap().layers;
        // A layer held by a key ends with a release nobody would recognize.
        let on = self.before.layers_toggled();
        let layers = on.filter_map(|id| names.get(usize::from(id.0)).cloned());
        let events = self.events.iter().map(|e| Event {
            at: e.at - start,
            what: e.what.clone(),
        });
        Recording {
            keyboards: self.before.keyboards().map(<[String]>::to_vec).collect(),
            start: Start {
                layers: layers.collect(),
                input_method: self.input_method.clone(),
                in_the_middle,
            },
            events: events.collect(),
            masked: false,
        }
    }
}
