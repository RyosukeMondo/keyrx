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
    /// The first key of a possible chord, which waits for the others.
    Gathering { since: Micros, within: Micros },
    /// A key of a chord that `first` began and keeps; the first of them that is
    /// released ends it.
    Member { first: Switch },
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
    /// When an undecided key becomes a hold or a key of its own.
    pub fn due(&self) -> Option<Micros> {
        match self {
            Self::Undecided { since, limit, .. } => Some(since.saturating_add(*limit)),
            Self::Gathering { since, within } => Some(since.saturating_add(*within)),
            _ => None,
        }
    }

    /// Whether it is there for other keys: undoing it changes what they mean. A
    /// combination such as `LCtrl+C` is not: its modifier belongs to its own
    /// key alone.
    fn colours_others(&self) -> bool {
        match self {
            Self::Keys(keys) => keys.iter().all(|k| k.is_modifier()),
            Self::Layer(_) | Self::Once { .. } => true,
            Self::Nothing
            | Self::Undecided { .. }
            | Self::Gathering { .. }
            | Self::Member { .. } => false,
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
    /// When the last key that typed something was pressed.
    pub typed_at: Option<Micros>,
}

impl Keys {
    /// Where `switch` is in `down`.
    pub fn place(&self, switch: Switch) -> Option<usize> {
        self.down.iter().position(|d| d.switch == switch)
    }

    /// The place of the key that is not decided yet: a tap-hold key, or the first
    /// of a possible chord. There is at most one: a key pressed while one is
    /// undecided waits, on any keyboard.
    pub fn undecided_at(&self) -> Option<usize> {
        let undecided = |d: &Down| matches!(d.did, Did::Undecided { .. } | Did::Gathering { .. });
        self.down.iter().position(undecided)
    }

    pub fn undecided(&self) -> Option<&Down> {
        self.down.get(self.undecided_at()?)
    }

    /// Whether releasing `switch` changes modifiers or layers. One that was
    /// down before the engine started does what its name says.
    pub fn colours_others(&self, switch: Switch) -> bool {
        let get = |switch| self.place(switch).and_then(|at| self.down.get(at));
        let down = match get(switch) {
            Some(Down {
                did: Did::Member { first },
                ..
            }) => get(*first),
            down => down,
        };
        down.map_or(switch.key.is_modifier(), |d| d.did.colours_others())
    }

    /// A key that did `did` was released. If it is one of a chord, the chord
    /// ends: its other keys do nothing more. Returns what is to undo.
    pub fn end_chord(&mut self, switch: Switch, did: Did) -> Did {
        let (first, mut undo) = match did {
            Did::Member { first } => (first, None),
            did => (switch, Some(did)),
        };
        for down in &mut self.down {
            if down.did == (Did::Member { first }) {
                down.did = Did::Nothing;
            } else if undo.is_none() && down.switch == first {
                undo = Some(core::mem::replace(&mut down.did, Did::Nothing));
            }
        }
        undo.unwrap_or(Did::Nothing)
    }

    /// Whether the undecided key waits for a chord.
    pub fn gathering(&self) -> bool {
        self.undecided()
            .is_some_and(|d| matches!(d.did, Did::Gathering { .. }))
    }

    /// How typing decides the undecided key.
    pub fn typing(&self) -> Option<Typing> {
        match self.undecided()?.did {
            Did::Undecided { typing, .. } => Some(typing),
            _ => None,
        }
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
