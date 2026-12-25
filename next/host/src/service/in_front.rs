//! What somebody says about the program in front, and for how long it counts.

use keyrx_engine::Micros;

use crate::beat::Beat;
use crate::orders::{InFront, Owner};
use crate::os::{Os, OsError};
use crate::protocol::{harmless, AppRulesOff, Reason};

use super::Service;

/// A source that says nothing for this long hangs, and the user may have gone
/// to another program long ago. It says something every 3 s.
const LEASE: Micros = 10_000_000;

const MOST_NAMES: usize = 8;

#[derive(Debug)]
pub(super) struct Source {
    /// Who says it, and until when that counts.
    from: Option<(Owner, Micros)>,
    /// The names of the program, none if no window has the keyboard; or why it
    /// is not known.
    now: Result<Vec<String>, Reason>,
    /// What the engine knows. The keys before a change have to be read first.
    told: Option<Vec<String>>,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            from: None,
            now: Err(Reason::AppsNotRunning),
            told: None,
        }
    }
}

impl Source {
    pub const fn until(&self) -> Option<Micros> {
        match self.from {
            Some((_, until)) => Some(until),
            None => None,
        }
    }

    pub fn has_news(&self) -> bool {
        self.now.as_ref().ok() != self.told.as_ref()
    }

    fn end(&mut self, because: Reason) {
        self.from = None;
        self.now = Err(because);
    }
}

impl<O: Os, B: Beat> Service<O, B> {
    /// Why the program in front is not known as long as nobody tells.
    #[must_use]
    pub fn with_in_front(mut self, before: Reason) -> Self {
        self.in_front.now = Err(before);
        self
    }

    /// `false`: somebody else says it already.
    pub(super) fn say_in_front(&mut self, now: InFront, owner: Owner) -> bool {
        if self.in_front.from.is_some_and(|(other, _)| other != owner) {
            return false;
        }
        let until = self.remap.os.now().saturating_add(LEASE);
        self.in_front.from = Some((owner, until));
        self.in_front.now = known(now);
        true
    }

    pub(super) fn in_front_gone(&mut self, owner: Owner) {
        if self.in_front.from.is_some_and(|(its, _)| its == owner) {
            self.in_front.end(Reason::AppsEnded);
        }
    }

    /// All keys up to `now` were read.
    pub(super) fn in_front_time(&mut self, now: Micros) -> Result<(), OsError> {
        if self.in_front.until().is_some_and(|until| until <= now) {
            self.in_front.end(Reason::AppsSilent);
        }
        if !self.in_front.has_news() {
            return Ok(());
        }
        let names = self.in_front.now.as_ref().ok().cloned();
        self.in_front.told.clone_from(&names);
        self.remap.set_app(now, names)
    }

    pub(super) fn app_rules_off(&self) -> Option<AppRulesOff> {
        let rules = self.app_rules.as_ref()?;
        let because = self.in_front.now.as_ref().err()?;
        Some(rules.off(because.clone()))
    }
}

/// With a reason no name counts. A program without a name could be any.
fn known(now: InFront) -> Result<Vec<String>, Reason> {
    if let Some(because) = now.because {
        return Err(because.from_outside());
    }
    let names = now.names.iter().map(|n| harmless(n));
    let names: Vec<_> = names.filter(|n| !n.is_empty()).take(MOST_NAMES).collect();
    if names.is_empty() && !now.names.is_empty() {
        return Err(Reason::ProgramWithoutName);
    }
    Ok(names)
}
