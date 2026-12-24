//! Which keys are down, and what they did: one list for all keyboards, because
//! modifiers and layers are for the whole computer.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::keymap::Typing;
use crate::{Key, LayerId, Micros, Ordinary, RuleId};

/// A key of one keyboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Switch {
    /// Index into the engine's keyboards.
    pub device: usize,
    pub key: Key,
}

/// A key goes down or up.
#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub at: Micros,
    pub switch: Switch,
    pub press: bool,
}

/// What a key that is down has done so far, and so what its release undoes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Did {
    /// These outputs are down.
    Keys(Vec<Key>),
    /// This layer is on.
    Layer(LayerId),
    /// Nothing to undo.
    Nothing,
    /// A tap-hold key that is not decided yet.
    Undecided {
        since: Micros,
        limit: Micros,
        typing: Typing,
    },
    /// A one-shot modifier; `used` says what was typed while it was down.
    /// `turn` counts such keys in the order they were pressed.
    Once {
        modifier: Key,
        since: Micros,
        used: Option<Ordinary>,
        turn: u32,
    },
}

impl Did {
    /// When an undecided key becomes a hold.
    pub fn due(&self) -> Option<Micros> {
        match self {
            Self::Undecided { since, limit, .. } => Some(since.saturating_add(*limit)),
            _ => None,
        }
    }

    /// Whether undoing it changes what other keys mean.
    fn colours_others(&self) -> bool {
        match self {
            Self::Keys(keys) => keys.iter().any(|k| k.is_modifier()),
            Self::Layer(_) | Self::Once { .. } => true,
            Self::Nothing | Self::Undecided { .. } => false,
        }
    }
}

/// A physical key that is down.
#[derive(Clone, Debug)]
pub struct Down {
    pub switch: Switch,
    pub rule: Option<RuleId>,
    pub did: Did,
}

/// A one-shot modifier waiting for the next key.
#[derive(Clone, Copy, Debug)]
pub struct Latch {
    pub switch: Switch,
    pub modifier: Key,
    pub since: Micros,
    pub timeout: Micros,
    pub turn: u32,
    /// Its time is over, but it waits for a key that was pressed before that.
    pub outlasts: bool,
}

impl Latch {
    /// When it ends by itself.
    pub fn due(&self) -> Option<Micros> {
        (self.timeout > 0).then(|| self.since.saturating_add(self.timeout))
    }
}

/// The keys of all keyboards.
#[derive(Clone, Debug, Default)]
pub struct Keys {
    /// Keys that are down, in the order they were pressed.
    pub down: Vec<Down>,
    /// Events held back until the undecided key is decided.
    pub waiting: VecDeque<KeyEvent>,
    /// In the order their keys were pressed.
    pub latches: Vec<Latch>,
    /// The next [`Did::Once`] turn.
    pub turn: u32,
}

impl Keys {
    /// Where `switch` is in `down`.
    pub fn place(&self, switch: Switch) -> Option<usize> {
        self.down.iter().position(|d| d.switch == switch)
    }

    /// The place of the tap-hold key that is not decided yet. There is at most
    /// one: a key pressed while one is undecided waits, on any keyboard.
    pub fn undecided_at(&self) -> Option<usize> {
        let undecided = |d: &Down| matches!(d.did, Did::Undecided { .. });
        self.down.iter().position(undecided)
    }

    pub fn undecided(&self) -> Option<&Down> {
        self.down.get(self.undecided_at()?)
    }

    /// Whether releasing `switch` changes modifiers or layers. One that was
    /// down before the engine started does what its name says.
    pub fn colours_others(&self, switch: Switch) -> bool {
        let down = self.place(switch).and_then(|at| self.down.get(at));
        down.map_or(switch.key.is_modifier(), |d| d.did.colours_others())
    }

    /// Whether typing may decide the undecided key.
    pub fn typing_decides(&self) -> bool {
        self.undecided().is_some_and(|d| {
            matches!(
                d.did,
                Did::Undecided {
                    typing: Typing::Decides,
                    ..
                }
            )
        })
    }

    /// When something happens by itself next, and on which keyboard.
    pub fn deadlines(&self) -> impl Iterator<Item = (Micros, usize)> + '_ {
        let hold = self.undecided();
        let hold = hold.and_then(|d| Some((d.did.due()?, d.switch.device)));
        let ends = move |l: &&Latch| hold.is_none() || !l.outlasts;
        let latches = self.latches.iter().filter(ends);
        latches
            .filter_map(|l| Some((l.due()?, l.switch.device)))
            .chain(hold)
    }

    pub fn at_rest(&self) -> bool {
        self.down.is_empty() && self.waiting.is_empty() && self.latches.is_empty()
    }
}
