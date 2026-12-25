//! Everything the window may do outside itself, without a window.
//!
//! There are three things: ask the service ([`Link`]), read profiles and write
//! those the app can write ([`Files`]), and open a profile in an editor
//! ([`editor`]). Nothing here opens a keyboard, a port or a script for writing.

pub mod editor;
mod files;
mod folders;
mod link;
mod recording;
mod replace;
pub mod script;
mod shell;
mod wire;

pub use files::{Files, Text};
pub use folders::Folders;
pub use link::{Ask, Link};
pub use recording::save as save_recording;
pub use shell::Shell;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Why something was not done, in the shape the service uses.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Refusal {
    pub kind: String,
    pub message: String,
    /// What is wrong with a profile, each with its line.
    #[serde(default)]
    pub problems: Vec<Value>,
}

impl Refusal {
    pub fn new(kind: &str, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
            problems: Vec::new(),
        }
    }

    pub(crate) fn files(message: impl Into<String>) -> Self {
        Self::new("files", message)
    }
}
