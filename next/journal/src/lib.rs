//! Recordings of typing.
//!
//! A [`Recording`] holds only what went into the engine: keys and times. What
//! came out, and why, is worked out again by [`replay`], so a recording stays
//! small and can be tried against a changed configuration.
//!
//! What a person types is private. [`Recorder`] keeps the last keys in memory
//! only, forgets them after a while, and masks every key that cannot influence
//! a decision before anything leaves it. See `docs/rebuild/11-design-debug.md`.
#![forbid(unsafe_code)]

mod chord_words;
mod explain;
pub mod facts;
mod follow;
mod mask;
mod reasons;
mod recorder;
mod recording;
mod replay;
mod sentences;
mod words;

pub use explain::{explain, Card, Kind, Step};
pub use facts::RuleRef;
pub use follow::{Follow, Press, Still, WasTap, Whose};
pub use mask::{mask, telling_keys, Reveals};
pub use recorder::Recorder;
pub use recording::{BadRecording, Event, InputMethod, Recording, Start, What};
pub use replay::{replay, replay_until, Handled};
pub use words::Language;
