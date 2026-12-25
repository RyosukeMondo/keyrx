//! Whether the user is there: a recording ends when the screen is locked or
//! somebody else sits at the computer.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    /// The session of the user is in front and not locked.
    Present,
    /// It is locked, or not in front, or there is none.
    Away,
    /// The system does not say.
    #[default]
    Unknown,
}

/// Is told of every change; `false` means that nobody listens any more.
pub type TellPresence = Box<dyn Fn(Presence) -> bool + Send>;

/// Starts to watch the session and returns at once.
pub type Watching = fn(TellPresence);
