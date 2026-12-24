//! Safety layer 2: a new profile goes away again unless somebody keeps it.

use keyrx_engine::Micros;

use crate::orders::{Owner, Profile, TellTrial};

/// Why the keyboards are left alone although there is a profile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Block {
    Paused,
    Emergency,
    Crashes,
}

/// A profile that was not kept yet.
pub struct Trial {
    /// What comes back.
    pub before: Option<Profile>,
    pub block_before: Option<Block>,
    pub owner: Owner,
    pub until: Micros,
    pub tell: TellTrial,
}
