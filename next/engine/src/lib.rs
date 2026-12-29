//! The keyboard state machine.
//!
//! [`Engine`] is a pure function of its inputs: key events and the time go in,
//! key output comes out. It never reads a clock, touches the OS, or iterates
//! an unordered map, so the same inputs always give the same outputs, and it
//! does not matter how often or how late the host calls [`Engine::advance`].
//!
//! Every choice it makes is reported to an [`Observer`] as a [`Decision`].
//! With [`Silent`] that costs nothing; with a recording observer the list
//! answers "why did this key come out like that?".
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod chord;
mod device;
mod engine;
mod glob;
mod hands;
mod key;
mod keymap;
mod keys;
mod layers;
mod observe;
mod oneshot;
mod output;
mod sending;
mod step;
mod taphold;

pub use device::same_language;
pub use engine::{DeviceId, Emit, Engine};
pub use glob::matches as matches_pattern;
pub use hands::Hand;
pub use key::{Key, Modifier, KEY_NAMES};
pub use keymap::{
    more_general, Action, Block, Hold, Keymap, LayerId, Rule, RuleId, Term, Typing, NEVER,
    USUAL_CHORD_TIME, USUAL_LIMIT,
};
pub use observe::{Decision, Ended, NoChord, Observer, Ordinary, Outcome, Silent, Skipped, Why};

/// Time in microseconds on the host's monotonic clock.
pub type Micros = u64;
