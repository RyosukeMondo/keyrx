//! Other programs that change keys. On a system where every program with a hook
//! gets the keys of the others, only one of them works, or neither as meant.

use crate::protocol::Reason;

/// Which of them run, and which the user wants beside keyrx.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Others {
    /// By the names people know.
    pub running: Vec<String>,
    /// The user said that keyrx works all the same, until it ends.
    pub allowed: Vec<String>,
}

impl Others {
    /// Whether keyrx leaves the keyboards to them.
    #[must_use]
    pub fn stands_by(&self) -> bool {
        self.running.iter().any(|name| !self.is_allowed(name))
    }

    fn is_allowed(&self, name: &str) -> bool {
        self.allowed.iter().any(|a| a.eq_ignore_ascii_case(name))
    }

    /// The user wants both, whatever happens then.
    pub fn allow_all(&mut self) {
        let new = self.running.iter().filter(|name| !self.is_allowed(name));
        let new: Vec<_> = new.cloned().collect();
        self.allowed.extend(new);
    }

    /// For people.
    #[must_use]
    pub fn note(&self) -> Option<Reason> {
        let programs = self.running.clone();
        Some(match programs.is_empty() {
            true => return None,
            false if self.stands_by() => Reason::StandsBy { programs },
            false => Reason::Beside { programs },
        })
    }
}
