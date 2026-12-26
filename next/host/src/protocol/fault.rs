//! Why a request failed.

use serde::{Deserialize, Serialize};

use super::{Problem, Reason};

/// Why a request failed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Fault {
    pub kind: FaultKind,
    pub message: String,
    /// The message as a kind with facts, if the service says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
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
            reason: None,
            problems: Vec::new(),
        }
    }
}

impl From<Reason> for Fault {
    fn from(reason: Reason) -> Self {
        Self {
            reason: Some(reason.clone()),
            ..Self::new(reason.fault_kind(), reason.to_string())
        }
    }
}
