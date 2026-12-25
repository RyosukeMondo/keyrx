//! What keyrx sends, and what the programs believe to be down because of it.
//!
//! On macOS each event says which modifiers are down, and a program looks there
//! and not at the presses before. So keyrx keeps count. It also repeats a key
//! that is held: macOS does that for keyboards only.

use keyrx_engine::Micros;

use crate::board::Board;
use crate::gate::Around;
use crate::keys::{Place, CAPS_LOCK, CAPS_LOCK_IS_ON};
use crate::machine::{Machine, Press};

#[derive(Clone, Copy, Debug)]
struct Repeat {
    place: Place,
    due: Micros,
}

pub struct Output {
    board: &'static Board,
    held: Vec<Place>,
    repeat: Option<Repeat>,
    /// Released while keys are hidden: perhaps macOS did not take that.
    owed: Vec<Place>,
    /// See [`crate::sight::View::is_blind`].
    pub blind: bool,
    pub caps_lock: bool,
}

impl Output {
    #[must_use]
    pub fn new(board: &'static Board) -> Self {
        Self {
            board,
            held: Vec::new(),
            repeat: None,
            // Of a worker before this one that the watchdog could not release.
            owed: board.held(),
            blind: false,
            caps_lock: false,
        }
    }

    #[must_use]
    pub const fn board(&self) -> &'static Board {
        self.board
    }

    /// The modifiers that are down for the programs. `passing`: those that
    /// keyrx has not stopped.
    #[must_use]
    pub fn flags(&self, passing: u64) -> u64 {
        let ours = self.held.iter().filter_map(|place| place.modifier());
        let lamp = if self.caps_lock { CAPS_LOCK_IS_ON } else { 0 };
        ours.fold(passing | lamp, |all, one| all | one)
    }

    pub fn send(
        &mut self,
        machine: &mut impl Machine,
        around: Around,
        keys: impl IntoIterator<Item = (Place, bool)>,
    ) {
        let mut presses = Vec::new();
        for (place, down) in keys {
            if place.code().is_none() || !self.count(machine, place, down) {
                continue;
            }
            presses.push(Press {
                place,
                down,
                again: false,
                flags: self.flags(around.passing) | place.own_flags(),
                layout: around.layout,
            });
        }
        if presses.is_empty() {
            return;
        }
        machine.send(&presses);
        if self.blind {
            // The watchdog has to know those that may not have arrived.
            return;
        }
        for press in presses.iter().filter(|p| !p.down) {
            if !self.held.contains(&press.place) {
                self.board.note(press.place, false);
            }
        }
    }

    /// `false`: there is nothing to send.
    fn count(&mut self, machine: &mut impl Machine, place: Place, down: bool) -> bool {
        if place == CAPS_LOCK {
            if down && !self.blind {
                self.caps_lock = machine.switch_caps_lock();
            }
            return down && !self.blind;
        }
        if down {
            // It would go into the field for the password.
            if self.blind {
                return false;
            }
            // Noted first: this process can end at any moment.
            self.board.note(place, true);
            self.owed.retain(|owed| *owed != place);
            self.held.retain(|held| *held != place);
            self.held.push(place);
            if place.repeats() {
                let due = machine.now().saturating_add(machine.repeats().0);
                self.repeat = Some(Repeat { place, due });
            }
            return true;
        }
        let before = self.held.len();
        self.held.retain(|held| *held != place);
        if self.repeat.is_some_and(|repeat| repeat.place == place) {
            self.repeat = None;
        }
        let was_held = self.held.len() < before;
        if was_held && self.blind {
            self.owed.push(place);
        }
        was_held
    }

    /// When the key that is held has to be sent again.
    #[must_use]
    pub fn next(&self) -> Option<Micros> {
        self.repeat.map(|repeat| repeat.due)
    }

    /// Sends it again if it is time.
    pub fn again(&mut self, machine: &mut impl Machine, around: Around) {
        let now = machine.now();
        let flags = self.flags(around.passing);
        let Some(repeat) = self.repeat.as_mut().filter(|r| r.due <= now) else {
            return;
        };
        // Those that are missed are not made up for.
        repeat.due = now.saturating_add(machine.repeats().1.max(1_000));
        let place = repeat.place;
        machine.send(&[Press {
            place,
            down: true,
            again: true,
            flags: flags | place.own_flags(),
            layout: around.layout,
        }]);
    }

    /// Keys are seen again: sends the releases that may not have arrived.
    pub fn settle(&mut self, machine: &mut impl Machine) {
        if !self.blind && !self.owed.is_empty() {
            let owed = std::mem::take(&mut self.owed);
            release(self.board, &owed, |presses| machine.send(presses));
        }
    }
}

/// Releases `keys`. The watchdog does this for a worker that is gone.
pub fn release(board: &Board, keys: &[Place], send: impl FnOnce(&[Press])) {
    let mut left: Vec<Place> = keys.to_vec();
    let up = |&place: &Place| {
        left.retain(|other| *other != place);
        let others = left.iter().filter_map(|other| other.modifier());
        Press {
            place,
            down: false,
            again: false,
            flags: others.fold(place.own_flags(), |all, one| all | one),
            layout: 0,
        }
    };
    let presses: Vec<Press> = keys.iter().map(up).collect();
    send(&presses);
    keys.iter().for_each(|place| board.note(*place, false));
}
