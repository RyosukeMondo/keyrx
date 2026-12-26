//! What worker and watchdog both see: a piece of memory without a name.
//!
//! macOS does not release a key that a dead program sent down, so the watchdog
//! has to know which ones (safety layer 4). Nothing of it is written anywhere.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::keys::Place;

const BITS: usize = 32;

/// All zero is a valid board: nothing is down.
#[repr(C)]
#[derive(Debug)]
pub struct Board {
    held: [AtomicU32; Place::NUMBERS / BITS],
    /// Goes up as long as the watchdog runs.
    watch: AtomicU32,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            held: std::array::from_fn(|_| AtomicU32::new(0)),
            watch: AtomicU32::new(0),
        }
    }
}

impl Board {
    fn cell(&self, place: Place) -> Option<(&AtomicU32, u32)> {
        let number = place.number();
        Some((self.held.get(number / BITS)?, 1 << (number % BITS)))
    }

    /// Before the key is sent down, or after it was sent up.
    pub fn note(&self, place: Place, down: bool) {
        let Some((cell, bit)) = self.cell(place) else {
            return;
        };
        if down {
            cell.fetch_or(bit, Ordering::SeqCst);
        } else {
            cell.fetch_and(!bit, Ordering::SeqCst);
        }
    }

    #[must_use]
    pub fn is_held(&self, place: Place) -> bool {
        let cell = self.cell(place);
        cell.is_some_and(|(cell, bit)| cell.load(Ordering::SeqCst) & bit != 0)
    }

    /// Every key that keyrx sent down and not up again.
    #[must_use]
    pub fn held(&self) -> Vec<Place> {
        let all = (0..Place::NUMBERS).filter_map(|n| u16::try_from(n).ok());
        all.map(Place).filter(|p| self.is_held(*p)).collect()
    }

    /// The watchdog runs.
    pub fn watched(&self) {
        self.watch.fetch_add(1, Ordering::Relaxed);
    }

    #[must_use]
    pub fn watch(&self) -> u32 {
        self.watch.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_its_own_bit() {
        let board = Board::default();
        Place::all().for_each(|place| board.note(place, true));
        assert_eq!(board.held(), Place::all().collect::<Vec<_>>());
        Place::all().for_each(|place| board.note(place, false));
        assert_eq!(board.held(), []);
    }
}
