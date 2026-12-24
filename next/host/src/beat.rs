//! The sign of life for the watchdog (safety layer 3).
//!
//! The loop that handles keys gives it itself. A separate thread would go on
//! beating while the keys are stuck.

use keyrx_engine::Micros;

/// Where the loop shows that it is alive.
pub trait Beat {
    /// Called in every round. `used`: a key was handled since the start.
    /// `false` if nobody watches any more.
    fn beat(&mut self, now: Micros, used: bool) -> bool;

    /// The latest time for the next call.
    fn next(&self) -> Micros;
}

/// No watchdog, for tests of the loop.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unwatched;

impl Beat for Unwatched {
    fn beat(&mut self, _: Micros, _: bool) -> bool {
        true
    }

    fn next(&self) -> Micros {
        Micros::MAX
    }
}
