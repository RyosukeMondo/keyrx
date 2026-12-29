//! The configuration file.
//!
//! ```toml
//! version = 1
//!
//! [[keyboard]]
//! match = "*"
//!
//! [keyboard.keys]
//! CapsLock = "Escape"
//! Space = { tap = "Space", hold_layer = "nav", after = 200 }
//!
//! [[keyboard.when]]
//! layer = "nav"
//! [keyboard.when.keys]
//! H = "Left"
//! ```
//!
//! [`parse`] reports every problem with its line; [`write`] is its inverse.
//!
//! A screen does not write a file again to change it: [`edit`] changes only the
//! lines concerned, by [`Changes`] that [`changes`] finds between two keymaps
//! and [`rebase`] fits to a file that changed meanwhile. [`take_back`] undoes
//! a write in a file that was saved again since, comments and all.
//!
//! [`check`] and [`notes`] look at the keymap alone, so they are right for any
//! form.
//!
//! The form of the file is this crate's secret. Everybody else has the text, a
//! [`keyrx_engine::Keymap`], [`Problem`]s and [`FILE_ENDING`], so another form
//! means another `parse` and `write` and nothing else; `next/lab/tests/architecture.rs`
//! holds the other crates to that.
#![forbid(unsafe_code)]

mod action;
mod back;
mod change;
mod check;
mod conditions;
mod edit;
mod layers;
mod limits;
mod notes;
mod parse;
mod suggest;
mod syntax;
mod write;

pub use back::take_back;
pub use change::{
    apply, changes, rebase, Change, Changes, Conflict, KeyboardIs, Place, Rebased, RuleIs, There,
    Unfit,
};
pub use check::check;
pub use conditions::is_language;
pub use edit::{edit, EditError, Edited, Removed};
pub use limits::{MOST_KEYBOARDS, MOST_KEYS, MOST_LAYERS, MOST_RULES};
pub use notes::notes;
pub use parse::parse;
pub use suggest::closest;
pub use write::{write, WriteError};

/// What the name of a configuration file ends in, without the dot.
pub const FILE_ENDING: &str = "toml";

/// Something wrong in the file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Problem {
    /// 1-based line, 0 if the problem has no single place.
    pub line: u32,
    pub message: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            0 => write!(f, "{}", self.message),
            line => write!(f, "line {line}: {}", self.message),
        }
    }
}
