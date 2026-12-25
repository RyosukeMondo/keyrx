//! What the service knows of one keyboard that is plugged in.

use keyrx_engine::{DeviceId, Key};

use crate::choice::Choice;
use crate::os::Keyboard;
use crate::protocol::{Device, DeviceState, Reason};

#[derive(Debug)]
pub enum Hold {
    Untouched,
    Waiting,
    /// Taken, and known to the engine by this id.
    Held(DeviceId),
    Failed(Reason),
}

#[derive(Debug)]
pub struct Board {
    pub keyboard: Keyboard,
    /// Whether no other keyrx uses it; `None`: not asked yet.
    pub mine: Option<bool>,
    pub hold: Hold,
    /// Keys that are down, by what the keyboard says.
    pub down: Vec<Key>,
    /// Keys that went down under another keymap: their release means nothing
    /// to this one.
    pub stale: Vec<Key>,
    pub unnamed_down: Vec<u32>,
}

impl Board {
    pub fn new(keyboard: Keyboard) -> Self {
        Self {
            keyboard,
            mine: None,
            hold: Hold::Untouched,
            down: Vec::new(),
            stale: Vec::new(),
            unnamed_down: Vec::new(),
        }
    }

    pub fn any_down(&self) -> bool {
        !self.down.is_empty() || !self.unnamed_down.is_empty()
    }

    /// For people and programs that ask.
    pub fn device(&self, choice: &Choice) -> Device {
        let (state, reason) = match &self.hold {
            Hold::Held(_) => (DeviceState::Held, None),
            Hold::Waiting => (DeviceState::WaitingForKeysUp, None),
            Hold::Failed(why) => (DeviceState::Failed, Some(why.clone())),
            Hold::Untouched if choice.takes(&self.keyboard.name) => (DeviceState::Untouched, None),
            Hold::Untouched => (DeviceState::NotChosen, None),
        };
        Device {
            name: self.keyboard.name.clone(),
            state,
            problem: reason.as_ref().map(Reason::to_string),
            reason,
        }
    }
}
