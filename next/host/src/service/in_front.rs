//! What somebody says about the program in front, and for how long it counts.

use keyrx_engine::Micros;

use crate::beat::Beat;
use crate::orders::{InFront, Owner};
use crate::os::{Os, OsError};
use crate::protocol::AppRulesOff;

use super::Service;

/// A source that says nothing for this long hangs, and the user may have gone
/// to another program long ago. It says something every 3 s.
const LEASE: Micros = 10_000_000;

/// Longer than any reason or name that makes sense.
const LONGEST: usize = 300;
const MOST_NAMES: usize = 8;

#[derive(Debug, Default)]
pub(super) struct Source {
    /// Who says it, and until when that counts.
    from: Option<(Owner, Micros)>,
    /// Why it is not known; without it, it is.
    because: Option<String>,
    /// Not told to the engine yet: the keys before it have to be read first.
    new: Option<Vec<String>>,
    told: Vec<String>,
}

fn harmless(text: &str) -> String {
    let text = text.chars().filter(|c| !c.is_control());
    text.take(LONGEST).collect()
}

impl Source {
    pub const fn until(&self) -> Option<Micros> {
        match self.from {
            Some((_, until)) => Some(until),
            None => None,
        }
    }

    pub const fn has_news(&self) -> bool {
        self.new.is_some()
    }

    fn tell(&mut self, names: Vec<String>) {
        self.new = (names != self.told).then_some(names);
    }

    fn end(&mut self, because: &str) {
        self.from = None;
        self.because = Some(because.to_owned());
        self.tell(Vec::new());
    }
}

impl<O: Os, B: Beat> Service<O, B> {
    /// Why the program in front is not known as long as nobody tells.
    #[must_use]
    pub fn with_in_front(mut self, before: &str) -> Self {
        self.in_front.because = Some(before.to_owned());
        self
    }

    /// `false`: somebody else says it already.
    pub(super) fn say_in_front(&mut self, now: InFront, owner: Owner) -> bool {
        if self.in_front.from.is_some_and(|(other, _)| other != owner) {
            return false;
        }
        let until = self.remap.os.now().saturating_add(LEASE);
        let its = &mut self.in_front;
        its.from = Some((owner, until));
        its.because = now.because.as_deref().map(harmless);
        let names = now.names.iter().map(|n| harmless(n));
        let names = names.filter(|n| !n.is_empty() && its.because.is_none());
        let names = names.take(MOST_NAMES).collect();
        its.tell(names);
        true
    }

    pub(super) fn in_front_gone(&mut self, owner: Owner) {
        if self.in_front.from.is_some_and(|(its, _)| its == owner) {
            self.in_front
                .end("the program that told it has ended (`keyrx apps`)");
        }
    }

    /// All keys up to `now` were read.
    pub(super) fn in_front_time(&mut self, now: Micros) -> Result<(), OsError> {
        if self.in_front.until().is_some_and(|until| until <= now) {
            let why = "the program that tells it does not answer (`keyrx apps`)";
            self.in_front.end(why);
        }
        let Some(names) = self.in_front.new.take() else {
            return Ok(());
        };
        self.in_front.told.clone_from(&names);
        self.remap.set_app(now, names)
    }

    pub(super) fn app_rules_off(&self) -> Option<AppRulesOff> {
        let rules = self.app_rules.as_ref()?;
        let because = self.in_front.because.clone()?;
        Some(AppRulesOff {
            because,
            ..rules.clone()
        })
    }
}
