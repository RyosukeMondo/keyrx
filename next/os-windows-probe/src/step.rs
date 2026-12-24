//! The steps of the measurement. In each the hook holds every key back until
//! its keyboard is known, at most [`crate::brake::LONGEST_WAIT`], and then
//! lets it pass. No key is ever stopped or sent.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    First,
    Second,
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub who: Who,
    /// How long to type, in seconds, from the first key.
    pub seconds: u64,
}

pub const STEPS: [Step; 2] = [
    Step {
        who: Who::First,
        seconds: 20,
    },
    Step {
        who: Who::Second,
        seconds: 20,
    },
];
