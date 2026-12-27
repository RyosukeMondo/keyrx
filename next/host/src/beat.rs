//! The sign of life for the watchdog (safety layer 3).
//!
//! The loop that handles keys gives it itself. A separate thread would go on
//! beating while the keys are stuck.

use keyrx_engine::Micros;

use crate::trial::Block;

/// What the loop says about itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sign {
    /// A key was handled since the start.
    pub used: bool,
    /// What the next process has to begin with, should this one crash.
    pub block: Option<Block>,
    /// It was asked to end and does so now. Nothing starts again after it,
    /// however it ends.
    pub stopping: bool,
    /// The loop hangs, and this process ends itself. Without a new [`Sign::block`]
    /// what was said of it before stays true.
    pub hangs: bool,
}

/// Where the loop shows that it is alive.
pub trait Beat {
    /// Called in every round. `false` if nobody watches any more.
    fn beat(&mut self, now: Micros, sign: Sign) -> bool;

    /// The latest time for the next call.
    fn next(&self) -> Micros;
}

/// What the watchdog reads: alive; alive, and a key was handled; ending; ending
/// because the loop hangs.
pub const ALIVE: u8 = b'.';
pub const USED: u8 = b'k';
pub const STOPPING: u8 = b'S';
pub const HANGS: u8 = b'H';

/// A sign on its way to the watchdog.
#[must_use]
pub fn letters(sign: Sign) -> [u8; 2] {
    let life = match sign {
        Sign {
            hangs: true,
            block: None,
            ..
        } => return [HANGS; 2],
        Sign { hangs: true, .. } => HANGS,
        Sign { stopping: true, .. } => STOPPING,
        Sign { used: true, .. } => USED,
        _ => ALIVE,
    };
    [life, Block::letter(sign.block)]
}

impl Beat for Box<dyn Beat> {
    fn beat(&mut self, now: Micros, sign: Sign) -> bool {
        (**self).beat(now, sign)
    }

    fn next(&self) -> Micros {
        (**self).next()
    }
}

/// No watchdog, for tests of the loop.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unwatched;

impl Beat for Unwatched {
    fn beat(&mut self, _: Micros, _: Sign) -> bool {
        true
    }

    fn next(&self) -> Micros {
        Micros::MAX
    }
}
