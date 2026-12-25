//! What keyrx sends, and what Windows believes to be down because of it.

use crate::board::Board;
use crate::keys::Place;
use crate::machine::{Machine, Press};

const ALT: [Place; 2] = [Place(0x38), Place(0xE038)];
const WIN: [Place; 2] = [Place(0xE05B), Place(0xE05C)];
/// A virtual key that nobody has. Between press and release of Alt or Win it
/// keeps the menu closed that Windows would open for that key alone (an idea
/// from the manual of AutoHotkey, `A_MenuMaskKey`).
const NOBODY: Place = Place(0xF0E8);

pub struct Output {
    board: &'static Board,
    /// The key pressed last, as long as it is down.
    last: Option<Place>,
    /// Releases that Windows has not taken, or perhaps not.
    owed: Vec<Place>,
    /// The window in front belongs to an administrator: Windows drops what is
    /// sent and does not say so.
    pub blind: bool,
}

impl Output {
    #[must_use]
    pub fn new(board: &'static Board) -> Self {
        Self {
            board,
            last: None,
            // Of a worker before this one that the watchdog could not release.
            owed: board.held(),
            blind: false,
        }
    }

    #[must_use]
    pub fn board(&self) -> &'static Board {
        self.board
    }

    pub fn send(&mut self, machine: &mut impl Machine, presses: &[Press]) {
        for press in presses.iter().filter(|p| p.down) {
            // Noted first: this process can end at any moment.
            self.board.note(press.place, true);
            self.owed.retain(|place| *place != press.place);
        }
        let taken = machine.send(presses);
        for (at, &Press { place, down }) in presses.iter().enumerate() {
            let arrived = at < taken;
            if down {
                self.last = Some(place);
            } else if self.last == Some(place) {
                self.last = None;
            }
            if !down && (!arrived || self.blind) {
                self.owed.push(place);
            } else if !down || !arrived {
                self.board.note(place, false);
            }
        }
    }

    /// The keyboard repeats a key, so the last key that is down is repeated.
    pub fn again(&mut self, machine: &mut impl Machine) {
        if let Some(place) = self.last {
            machine.send(&[Press { place, down: true }]);
        }
    }

    /// Whether there are releases to send once more.
    #[must_use]
    pub fn is_owing(&self) -> bool {
        !self.blind && !self.owed.is_empty()
    }

    /// Sends the releases that did not arrive.
    pub fn settle(&mut self, machine: &mut impl Machine) {
        if self.is_owing() {
            let owed = std::mem::take(&mut self.owed);
            self.owed = release(self.board, &owed, |presses| machine.send(presses));
        }
    }
}

/// Releases `keys`; returns those that Windows did not take. The watchdog does
/// this for a worker that is gone.
pub fn release(board: &Board, keys: &[Place], send: impl FnOnce(&[Press]) -> usize) -> Vec<Place> {
    let opens_a_menu = keys.iter().any(|k| ALT.contains(k) || WIN.contains(k));
    let nobody = [true, false].map(|down| Press {
        place: NOBODY,
        down,
    });
    let first = if opens_a_menu { &nobody[..] } else { &[] };
    let up = |&place| Press { place, down: false };
    let presses: Vec<Press> = first.iter().copied().chain(keys.iter().map(up)).collect();
    let taken = send(&presses).saturating_sub(first.len());
    let (done, left) = keys.split_at(taken.min(keys.len()));
    done.iter().for_each(|place| board.note(*place, false));
    left.to_vec()
}
