//! Which keyboards the service may take.

use serde::{Deserialize, Serialize};

/// Nothing is taken that was not asked for: a service started by mistake must
/// not take a keyboard.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// Keyboards with exactly one of these names.
    Named(Vec<String>),
    All,
}

impl Choice {
    /// `None` if neither was asked for, or both.
    #[must_use]
    pub fn from_options(devices: &[String], all: bool) -> Option<Self> {
        match (devices.is_empty(), all) {
            (true, true) => Some(Self::All),
            (false, false) => Some(Self::Named(devices.to_vec())),
            _ => None,
        }
    }

    #[must_use]
    pub fn takes(&self, name: &str) -> bool {
        match self {
            Self::Named(names) => names.iter().any(|n| n == name),
            Self::All => true,
        }
    }
}
