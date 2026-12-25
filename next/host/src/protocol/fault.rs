//! Why a request failed.

use serde::{Deserialize, Serialize};

use super::Problem;

/// Why a request failed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Fault {
    pub kind: FaultKind,
    pub message: String,
    /// What is wrong with the profile, each with its line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<Problem>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultKind {
    NotUnderstood,
    /// The service speaks another [`VERSION`](super::VERSION).
    OtherVersion,
    NoSuchProfile,
    /// No rules are running.
    NoProfile,
    BadProfile,
    NotRecording,
    NoTrial,
    /// The key loop did not answer in time.
    Busy,
    /// Reading or writing a file failed.
    Files,
    /// Only said by the CLI: no service listens on the socket.
    NoService,
}

impl Fault {
    pub fn new(kind: FaultKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            problems: Vec::new(),
        }
    }
}
