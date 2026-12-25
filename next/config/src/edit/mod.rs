//! Changes in the text of a file: only the lines concerned change.

use keyrx_engine::{Key, Term};

use crate::{Changes, Problem, Unfit, WriteError};

/// A file with changes made in it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Edited {
    pub text: String,
    /// Every comment that is gone, in the order of the old file.
    pub removed: Vec<Removed>,
    /// The layers that `removed` speaks of.
    pub layers: Vec<String>,
}

/// A comment that went with what it belonged to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Removed {
    /// Its line in the old file.
    pub line: u32,
    /// With its `#`.
    pub text: String,
    pub keyboard: String,
    /// The rule it belonged to; `None` if to a keyboard or to conditions.
    pub rule: Option<(Vec<Key>, Vec<Term>)>,
}

/// Why nothing was changed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EditError {
    /// The file cannot be read as it is.
    NotRead(Vec<Problem>),
    /// The file says something else than the changes began with: rebase them.
    Unfit(Unfit),
    /// A file has no words for it.
    CannotSay(WriteError),
    /// The file could not be read afterwards; the lines are those it would have.
    WouldNotRead(Vec<Problem>),
    /// It cannot be done without writing other lines again.
    NotInPlace(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let first = |problems: &[Problem]| problems.first().map(ToString::to_string);
        match self {
            Self::NotRead(problems) => {
                let first = first(problems).unwrap_or_default();
                write!(f, "the file cannot be read: {first}")
            }
            Self::Unfit(unfit) => unfit.fmt(f),
            Self::CannotSay(error) => error.fmt(f),
            Self::WouldNotRead(problems) => {
                let first = first(problems).unwrap_or_default();
                write!(f, "the file could not be read afterwards: {first}")
            }
            Self::NotInPlace(why) => write!(f, "this cannot be changed in place: {why}"),
        }
    }
}

impl std::error::Error for EditError {}

/// Makes `changes` in `text`.
///
/// # Errors
///
/// When that is not possible. The file is never written anew instead.
pub fn edit(_text: &str, _changes: &Changes) -> Result<Edited, EditError> {
    Err(EditError::NotInPlace("not built yet".into()))
}
