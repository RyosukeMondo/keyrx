//! Safety layer 2: a new profile goes away again unless somebody keeps it.

use keyrx_engine::Micros;

use serde::{Deserialize, Serialize};

use crate::orders::{Owner, Profile, TellTrial};

/// Why the keyboards are left alone although there is a profile.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Block {
    Paused,
    Emergency,
    /// It hung, and more was pressed meanwhile than the system could keep. The
    /// emergency keys may have been among it.
    KeysLost,
    /// It crashed too often, or crashes cannot be counted.
    Crashes,
}

impl Block {
    /// The byte that tells the watchdog.
    #[must_use]
    pub fn letter(this: Option<Self>) -> u8 {
        match this {
            Some(Self::Paused) => b'P',
            Some(Self::Emergency) => b'E',
            Some(Self::KeysLost) => b'L',
            // The watchdog counts them itself, and still knows of a pause.
            Some(Self::Crashes) => b'C',
            None => b'R',
        }
    }

    /// What [`Block::letter`] said; `None` if that says nothing new.
    #[must_use]
    pub fn of_letter(letter: u8) -> Option<Option<Self>> {
        match letter {
            b'P' => Some(Some(Self::Paused)),
            b'E' => Some(Some(Self::Emergency)),
            b'L' => Some(Some(Self::KeysLost)),
            b'R' => Some(None),
            _ => None,
        }
    }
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
