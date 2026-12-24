//! What a comparison of the engines found.

use std::collections::{BTreeMap, BTreeSet};

use keyrx_engine::{Emit, RuleId};

use crate::changed::Cause;

/// What a comparison found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub streams: u64,
    /// Streams compared from the first event to the last.
    pub whole: u64,
    /// Key events both engines were compared on.
    pub events: u64,
    /// Keys the new engine sent in them.
    pub sent: u64,
    /// Tap-hold decisions the new engine made in them.
    pub decided: u64,
    /// Streams that ended early because from there on the engines may differ.
    pub ended: BTreeMap<Cause, u64>,
    /// Steps that no chance led to: everything tried would have made the
    /// engines differ, so the stream took a step on its way out.
    pub led: u64,
    pub differences: Vec<Difference>,
    /// Rules that were used, by block.
    pub used: BTreeSet<(usize, RuleId)>,
}

/// The first place where a stream differs.
#[derive(Clone, Debug)]
pub struct Difference {
    pub seed: u64,
    pub event: u64,
    pub old: Vec<Emit>,
    pub new: Vec<Emit>,
    /// The latest events, for a person to read.
    pub before: Vec<String>,
}

impl Report {
    pub fn add(&mut self, other: Self) {
        self.streams += other.streams;
        self.whole += other.whole;
        self.events += other.events;
        self.sent += other.sent;
        self.decided += other.decided;
        self.led += other.led;
        for (cause, count) in other.ended {
            *self.ended.entry(cause).or_default() += count;
        }
        self.differences.extend(other.differences);
        self.used.extend(other.used);
    }
}
