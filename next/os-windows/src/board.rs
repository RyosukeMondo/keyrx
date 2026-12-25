//! What worker and watchdog both see: a piece of memory without a name.
//!
//! Windows does not release a key that a dead program sent down, so the
//! watchdog has to know which ones (safety layer 4). Nothing of it is ever
//! written anywhere else.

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
    /// Since when a key is with the hook of another program; 0: it is not.
    with_others: AtomicU32,
    /// When such a hook was slow last; 0: never.
    slow_at: AtomicU32,
}

/// Longer than this in the hooks of others is slow.
const SLOW: u32 = 200;
/// A worker that ends so soon after it ended because of that.
const BLAME: u32 = 3_000;

impl Default for Board {
    fn default() -> Self {
        Self {
            held: std::array::from_fn(|_| AtomicU32::new(0)),
            watch: AtomicU32::new(0),
            with_others: AtomicU32::new(0),
            slow_at: AtomicU32::new(0),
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
        let all = (0..Place::NUMBERS).map(Place::of_number);
        all.filter(|place| self.is_held(*place)).collect()
    }

    /// The hook hands a key on to the hooks of other programs and waits. All
    /// times are milliseconds since the computer started, the same in both
    /// processes. `false`: one is out already, and only that one comes `back`.
    pub fn hand_on(&self, now: u32) -> bool {
        let free = self.with_others.load(Ordering::SeqCst) == 0;
        if free {
            self.with_others.store(now.max(1), Ordering::SeqCst);
        }
        free
    }

    pub fn back(&self, now: u32) {
        let since = self.with_others.swap(0, Ordering::SeqCst);
        if since != 0 && now.wrapping_sub(since) > SLOW {
            self.slow_at.store(now.max(1), Ordering::SeqCst);
        }
    }

    /// How long the hooks of others have had a key now.
    #[must_use]
    pub fn with_others(&self, now: u32) -> Option<u32> {
        let since = self.with_others.load(Ordering::SeqCst);
        (since != 0).then(|| now.wrapping_sub(since))
    }

    /// Whether another program held up a worker that ended now.
    #[must_use]
    pub fn others_are_slow(&self, now: u32) -> bool {
        let slow_at = self.slow_at.load(Ordering::SeqCst);
        self.with_others(now).is_some_and(|since| since > SLOW)
            || slow_at != 0 && now.wrapping_sub(slow_at) < BLAME
    }

    /// A new worker starts: nothing is out, whatever the last one left.
    pub fn forget_others(&self) {
        self.with_others.store(0, Ordering::SeqCst);
        self.slow_at.store(0, Ordering::SeqCst);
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
    fn only_a_slow_hook_of_another_program_is_an_excuse() {
        let board = Board::default();
        assert!(!board.others_are_slow(5_000), "nobody else is there");
        assert!(board.hand_on(5_000));
        assert!(!board.others_are_slow(5_100), "that is usual");
        assert!(board.others_are_slow(5_300), "it still has the key");
        board.back(5_150);
        assert!(!board.others_are_slow(5_300), "it was quick");
        assert!(board.hand_on(6_000));
        // Meanwhile another key comes; its end is not the end of the first.
        assert!(!board.hand_on(6_100));
        assert_eq!(board.with_others(6_400), Some(400));
        board.back(6_400);
        assert_eq!(board.with_others(6_400), None);
        assert!(board.others_are_slow(8_000));
        assert!(!board.others_are_slow(9_500), "long ago");
        board.forget_others();
        assert!(!board.others_are_slow(6_500));
    }

    #[test]
    fn the_clock_of_milliseconds_may_start_again() {
        let board = Board::default();
        assert!(board.hand_on(u32::MAX - 100));
        assert!(board.others_are_slow(400));
    }
}
