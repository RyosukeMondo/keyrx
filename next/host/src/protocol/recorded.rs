//! What is told of a recording. The rules can change while it runs, so it has a
//! part for each set of rules.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Place, RuleRef};

/// The keys typed under one set of rules, each explained by those rules. The
/// lists have one entry for each key, in the same order.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Explained {
    /// Microseconds from the beginning of the oldest part to that of this one.
    /// Every other time in it counts from its own beginning.
    #[serde(default)]
    pub begins: u64,
    /// `None`: there were no rules.
    #[serde(default)]
    pub profile: Option<String>,
    /// Of those rules, for [`Ask::RulesOf`](super::Ask::RulesOf); empty if
    /// there were none.
    pub fingerprint: String,
    /// `keyrx_journal::Card`, oldest first.
    pub cards: Vec<Value>,
    /// Where the rule of each card is.
    pub places: Vec<Option<Place>>,
    /// That rule.
    pub rules: Vec<Option<RuleRef>>,
    /// What the engine decided about each key. See [`crate::facts`].
    pub facts: Vec<Vec<Value>>,
    /// Recording began while a key was down: answers can be wrong until that
    /// key was released.
    pub in_the_middle: bool,
}

/// Keys typed before the rules changed.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ExplainedBefore {
    #[serde(flatten)]
    pub part: Explained,
    /// When these rules ended, counted like the other times in this part.
    pub changed_at: u64,
    pub changed: Changed,
}

/// How other rules came into use.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Changed {
    /// A profile was put on trial.
    TrialBegan,
    /// A trial ended and the rules from before came back.
    TrialEnded,
}

/// The text of a recording file with the keys typed before the rules changed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct SavedBefore {
    pub recording: String,
    /// The profile it was typed with.
    pub profile: Option<String>,
    pub changed: Changed,
}
