//! Rules that do not apply here, and why.

use serde::{Deserialize, Serialize};

use super::{Place, Reason};

/// The rules for one keyboard, on a system that does not tell keyboards apart.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct RulesOff {
    #[serde(rename = "match")]
    pub pattern: String,
    pub rules: usize,
    /// Where they are, in order.
    pub places: Vec<Place>,
    pub because: String,
    /// The same as a kind with facts.
    pub reason: Reason,
}

/// The rules for single programs while it is not known which one is in front.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct AppRulesOff {
    /// This many are off.
    pub rules: usize,
    /// Where they are, in order.
    pub places: Vec<Place>,
    /// This many are for all programs but some, and apply in those, too.
    pub everywhere: usize,
    pub because: String,
    /// The same as a kind with facts.
    pub reason: Reason,
}
