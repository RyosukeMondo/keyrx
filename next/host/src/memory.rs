//! The latest typing, across changes of the rules.
//!
//! A [`Recorder`] knows one set of rules. When others come, its recording is
//! kept as it is with the rules it was made by, and a new one begins, so that
//! every key is explained by the rules that handled it.

use std::collections::VecDeque;

use keyrx_engine::{Engine, Micros};
use keyrx_journal::{Event, Recorder, Reveals};

use crate::orders::{Changed, Profile, Recorded, Stretch};

/// A recorder keeps this many events, none older than this.
const MOST: usize = 4_000;
const AGE: Micros = 120_000_000;

/// So many changes of the rules are remembered, however fast they come.
const CHANGES: usize = 8;

#[derive(Default)]
pub struct Memory(Option<Running>);

struct Running {
    now: Part,
    /// Oldest first.
    before: VecDeque<(Part, Changed)>,
}

/// The typing under one set of rules.
struct Part {
    recorder: Recorder,
    /// The rules; `None`: there are none.
    profile: Option<Profile>,
    /// The time of the last event.
    last: Option<Micros>,
    /// The latest time the engine was told.
    now: Micros,
}

impl Part {
    fn new(engine: &Engine, profile: Option<Profile>) -> Self {
        let mut recorder = Recorder::default();
        recorder.start(engine, MOST, AGE);
        Self {
            recorder,
            profile,
            last: None,
            now: engine.now(),
        }
    }

    /// Times in it count from its first event.
    fn stretch(&self) -> Stretch {
        let recording = self.recorder.take(Reveals::AllKeys);
        let length = recording.events.last().map(|e| e.at);
        let began = length
            .zip(self.last)
            .map(|(l, last)| last.saturating_sub(l));
        let began = began.unwrap_or(self.now);
        Stretch {
            recording,
            profile: self.profile.clone(),
            began,
            until: self.now.saturating_sub(began),
        }
    }
}

impl Memory {
    /// Begins with nothing. `engine` handles the keyboards, as it is now.
    pub fn start(&mut self, engine: &Engine, profile: Option<Profile>) {
        self.0 = Some(Running {
            now: Part::new(engine, profile),
            before: VecDeque::new(),
        });
    }

    /// Forgets everything.
    pub fn stop(&mut self) {
        self.0 = None;
    }

    pub fn is_on(&self) -> bool {
        self.0.is_some()
    }

    /// Other rules apply from now on, in this new `engine`.
    pub fn rules_changed(&mut self, engine: &Engine, new: Option<Profile>, how: Changed) {
        let Some(running) = &mut self.0 else { return };
        let old = std::mem::replace(&mut running.now, Part::new(engine, new));
        if old.last.is_some() {
            running.before.push_back((old, how));
        }
        if running.before.len() > CHANGES {
            running.before.pop_front();
        }
    }

    /// A keyboard was attached to the engine.
    pub fn attach(&mut self, names: Vec<String>) {
        if let Some(running) = &mut self.0 {
            running.now.recorder.attach(names);
        }
    }

    pub fn see(&mut self, event: Event) {
        if let Some(Running { now: part, .. }) = &mut self.0 {
            part.now = part.now.max(event.at);
            part.last = Some(part.now);
            part.recorder.see(event);
        }
    }

    /// Time passes: drops what is too old, whichever rules it was typed by.
    pub fn passes(&mut self, now: Micros) {
        let Some(running) = &mut self.0 else { return };
        running.now.now = running.now.now.max(now);
        running.now.recorder.passes(now);
        let old = |part: &Part| part.last.is_none_or(|at| at.saturating_add(AGE) < now);
        running.before.retain(|(part, _)| !old(part));
        for (part, _) in &mut running.before {
            part.recorder.passes(now);
        }
    }

    /// Every key by its name.
    pub fn take(&self) -> Option<Recorded> {
        let running = self.0.as_ref()?;
        let before = running.before.iter();
        Some(Recorded {
            before: before.map(|(part, how)| (part.stretch(), *how)).collect(),
            now: running.now.stretch(),
        })
    }
}
