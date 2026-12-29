//! What is different between two configurations, as a list that can be kept,
//! undone, and fitted to a configuration that changed meanwhile.
//!
//! Two configurations are the same here if every key does the same: the order
//! in which rules for *different* keys are written, layers nobody uses, and the
//! spelling of a pattern (`Firefox*`, `firefox*`) are no differences.

mod diff;
mod draft;
mod order;
mod rebase;

pub use diff::changes;
pub use draft::apply;
pub use rebase::{rebase, Conflict, Rebased};

pub(crate) use draft::{keys_of, usual_rule, when_of, Draft, DraftBlock, When};

use keyrx_engine::{Action, Hand, Key, Micros, Term};

/// Some changes, one after the other.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Changes {
    /// The layers that the changes speak of, like [`keyrx_engine::Keymap::layers`].
    pub layers: Vec<String>,
    pub list: Vec<Change>,
}

/// One difference. `was` is what the configuration said before: a change is only
/// made where that is still so.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Change {
    /// What one key or chord does under some conditions. `None`: no rule.
    Rule {
        at: Place,
        was: Option<RuleIs>,
        now: Option<RuleIs>,
    },
    /// How soon the keys of a chord follow each other.
    ChordTime {
        keyboard: String,
        was: Micros,
        now: Micros,
    },
    /// Whether each key has only its own modifiers and those the user holds.
    ExactModifiers {
        keyboard: String,
        was: bool,
        now: bool,
    },
    /// The hand that types a key. `None`: the usual one.
    Hand {
        keyboard: String,
        key: Key,
        was: Option<Hand>,
        now: Option<Hand>,
    },
    /// Whether there are rules of their own for these keyboards. They begin
    /// and end without any: what they say are changes of their own.
    Keyboard {
        keyboard: String,
        was: Option<KeyboardIs>,
        now: Option<KeyboardIs>,
    },
}

/// Where a rule is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Place {
    /// The pattern of the keyboards.
    pub keyboard: String,
    /// One key, or those of a chord in any order.
    pub keys: Vec<Key>,
    pub when: Vec<Term>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RuleIs {
    pub action: Action,
    /// Of the rules for the same keys, the one with these conditions is tried
    /// next. `None`: the usual place, behind all but the more general ones. If
    /// it is the same before and after the change, the rule stays where it is.
    pub before: Option<Vec<Term>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeyboardIs {
    /// The pattern that is tried next. `None`: the usual place, before the first
    /// one that takes these keyboards, too, or else the last. If it is the same
    /// before and after the change, the keyboard stays where it is.
    pub before: Option<String>,
}

/// What the configuration says instead of `was`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum There {
    Rule(Option<Action>),
    ChordTime(Micros),
    ExactModifiers(bool),
    Hand(Option<Hand>),
    /// Rules for these keyboards, or none.
    Keyboard(bool),
    /// The keyboard should go, but it says more than the changes know of.
    More {
        rules: usize,
    },
}

/// A change that does not fit: the one with the number `change`, from 0.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Unfit {
    pub change: usize,
    /// Its layers are those of the configuration.
    pub there: There,
    pub layers: Vec<String>,
}

impl std::fmt::Display for Unfit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let number = self.change + 1;
        write!(
            f,
            "change {number} is for a configuration that says something else there"
        )
    }
}

impl std::error::Error for Unfit {}

impl Change {
    /// The pattern of the keyboards it is about.
    #[must_use]
    pub fn keyboard(&self) -> &str {
        match self {
            Self::Rule { at, .. } => &at.keyboard,
            Self::ChordTime { keyboard, .. }
            | Self::ExactModifiers { keyboard, .. }
            | Self::Hand { keyboard, .. }
            | Self::Keyboard { keyboard, .. } => keyboard,
        }
    }

    /// The change that takes this one back.
    #[must_use]
    pub fn inverse(&self) -> Self {
        let mut back = self.clone();
        match &mut back {
            Self::Rule { was, now, .. } => std::mem::swap(was, now),
            Self::ChordTime { was, now, .. } => std::mem::swap(was, now),
            Self::ExactModifiers { was, now, .. } => std::mem::swap(was, now),
            Self::Hand { was, now, .. } => std::mem::swap(was, now),
            Self::Keyboard { was, now, .. } => std::mem::swap(was, now),
        }
        back
    }
}

impl Changes {
    /// The changes that take these back.
    #[must_use]
    pub fn inverse(&self) -> Self {
        Self {
            layers: self.layers.clone(),
            list: self.list.iter().rev().map(Change::inverse).collect(),
        }
    }
}
