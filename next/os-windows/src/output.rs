//! What keyrx sends, and what Windows believes to be down because of it.

use crate::board::Board;
use crate::keys::{Place, BREAK, PAUSE_KEY};
use crate::machine::{Machine, Press};

const ALT: [Place; 2] = [Place(0x38), Place(0xE038)];
const WIN: [Place; 2] = [Place(0xE05B), Place(0xE05C)];
const CTRL: [Place; 2] = [Place(0x1D), Place(0xE01D)];
/// Together with Win it locks the screen.
const L: Place = Place(0x26);
/// The keys that change others, in the words for people.
const CHANGE_OTHERS: [(Place, &str); 8] = [
    (Place(0x1D), "left Ctrl"),
    (Place(0xE01D), "right Ctrl"),
    (Place(0x2A), "left Shift"),
    (Place(0x36), "right Shift"),
    (Place(0x38), "left Alt"),
    (Place(0xE038), "right Alt"),
    (Place(0xE05B), "left Windows key"),
    (Place(0xE05C), "right Windows key"),
];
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
    /// Keys that the rules hold but that Windows got released, see
    /// [`Output::expand`].
    lent: Vec<Place>,
    /// The window in front belongs to an administrator: Windows drops what is
    /// sent and does not say so.
    pub blind: bool,
}

impl Output {
    /// `blind`: asked at this moment. A guess would lose what is still down.
    #[must_use]
    pub fn new(board: &'static Board, blind: bool) -> Self {
        Self {
            board,
            last: None,
            // Of a worker before this one that the watchdog could not release.
            owed: board.held(),
            lent: Vec::new(),
            blind,
        }
    }

    #[must_use]
    pub fn board(&self) -> &'static Board {
        self.board
    }

    pub fn send(&mut self, machine: &mut impl Machine, presses: &[Press]) {
        let mut held = self.board.held();
        let mut all = Vec::with_capacity(presses.len());
        for press in presses {
            for press in self.expand(*press, &held) {
                held.retain(|place| *place != press.place);
                if press.down {
                    held.push(press.place);
                }
                all.push(press);
            }
        }
        self.send_all(machine, &all);
    }

    /// What Windows needs to be told for one press.
    ///
    /// Win+L locks the screen, and there Windows takes no release: Win would
    /// stay down. So both go up at once, and Win comes down again before the
    /// next key if the hand still holds it. Pause with Ctrl is another key.
    fn expand(&mut self, press: Press, held: &[Place]) -> Vec<Press> {
        let Press { place, down } = press;
        let is_lent = self.lent.contains(&place);
        self.lent.retain(|lent| *lent != place);
        if is_lent && !down {
            return Vec::new();
        }
        let is_held = |place: &Place| held.contains(place);
        if place == PAUSE_KEY {
            let with_ctrl = CTRL.iter().any(is_held);
            let is_break = if down { with_ctrl } else { is_held(&BREAK) };
            let place = if is_break { BREAK } else { PAUSE_KEY };
            return vec![Press { place, down }];
        }
        if !down {
            return vec![press];
        }
        let (again, others) = self.lent.iter().partition(|lent| WIN.contains(lent));
        let again: Vec<Place> = again;
        self.lent = others;
        let mut all: Vec<Press> = again.iter().map(|&place| Press { place, down }).collect();
        all.push(press);
        if place == L {
            let win = WIN.into_iter().filter(|w| is_held(w) || again.contains(w));
            let win: Vec<Place> = win.collect();
            if !win.is_empty() {
                let up = [L].into_iter().chain(win);
                self.lent = up.collect();
            }
            let up = |&place| Press { place, down: false };
            all.extend(self.lent.iter().map(up));
        }
        all
    }

    /// Keys that change others and that Windows did not let go, with their names
    /// for people.
    pub fn stuck(&self) -> impl Iterator<Item = (Place, &'static str)> + '_ {
        let owed = |(place, _): &(Place, _)| self.owed.contains(place);
        CHANGE_OTHERS.into_iter().filter(owed)
    }

    fn send_all(&mut self, machine: &mut impl Machine, presses: &[Press]) {
        if presses.is_empty() {
            return;
        }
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

    /// A hand holds these now, not keyrx: the programs get the real release.
    pub fn hand_over(&mut self, places: &[Place]) {
        places
            .iter()
            .for_each(|place| self.board.note(*place, false));
        self.last = self.last.filter(|last| !places.contains(last));
    }

    /// Whether there are releases to send once more.
    #[must_use]
    pub fn is_owing(&self) -> bool {
        !self.blind && !self.owed.is_empty()
    }

    /// Whether anything waits for the ordinary desktop.
    #[must_use]
    pub fn has_owed(&self) -> bool {
        !self.owed.is_empty()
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
