//! A few strokes that wait for their other view. A stroke leaves as soon as it
//! is matched or too old, and its place is overwritten.

use crate::code::Stroke;
use crate::Micros;

/// A key held down repeats every 33 ms at the fastest, so an older entry
/// belongs to another stroke.
pub const TOO_OLD: Micros = 30_000;
/// More strokes than two people type in [`TOO_OLD`].
const PLACES: usize = 32;

#[derive(Clone, Copy)]
struct Place<T> {
    at: Micros,
    stroke: Stroke,
    /// `None` in an empty place.
    note: Option<T>,
}

impl<T> Place<T> {
    const EMPTY: Self = Self {
        at: 0,
        stroke: Stroke::FORGOTTEN,
        note: None,
    };
}

pub struct Shelf<T> {
    places: [Place<T>; PLACES],
}

impl<T: Copy> Shelf<T> {
    pub fn new() -> Self {
        Self {
            places: [Place::EMPTY; PLACES],
        }
    }

    /// Gives back the note of the oldest stroke if there was no place left.
    pub fn put(&mut self, at: Micros, stroke: Stroke, note: T) -> Option<T> {
        let oldest = self
            .places
            .iter_mut()
            .min_by_key(|p| (p.note.is_some(), p.at))?;
        let lost = oldest.note;
        *oldest = Place {
            at,
            stroke,
            note: Some(note),
        };
        lost
    }

    /// Takes the oldest equal stroke off the shelf.
    pub fn take(&mut self, stroke: Stroke) -> Option<(Micros, T)> {
        let place = self
            .places
            .iter_mut()
            .filter(|p| p.note.is_some() && p.stroke == stroke)
            .min_by_key(|p| p.at)?;
        let found = place.note.map(|note| (place.at, note));
        *place = Place::EMPTY;
        found
    }

    /// Forgets old strokes; `f` gets their notes.
    pub fn forget(&mut self, now: Micros, mut f: impl FnMut(T)) {
        for place in &mut self.places {
            if now.saturating_sub(place.at) > TOO_OLD {
                if let Some(note) = place.note {
                    f(note);
                    *place = Place::EMPTY;
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn key(scan: u32) -> Stroke {
        Stroke::from_hook(scan, false, true).unwrap()
    }

    fn is_clean(shelf: &Shelf<u8>) -> bool {
        let clean = |p: &Place<u8>| p.stroke == Stroke::FORGOTTEN && p.note.is_none();
        shelf.places.iter().all(clean)
    }

    #[test]
    fn equal_strokes_leave_in_order_and_nothing_stays() {
        let mut shelf = Shelf::new();
        shelf.put(5, key(7), 1);
        shelf.put(6, key(7), 2);
        shelf.put(4, key(8), 3);
        assert_eq!(shelf.take(key(7)), Some((5, 1)));
        assert_eq!(shelf.take(key(7)), Some((6, 2)));
        assert_eq!(shelf.take(key(7)), None);
        assert_eq!(shelf.take(key(8)), Some((4, 3)));
        assert!(is_clean(&shelf));
    }

    #[test]
    fn an_old_stroke_is_forgotten_and_told() {
        let mut shelf = Shelf::new();
        shelf.put(5, key(7), 1);
        let mut told = Vec::new();
        shelf.forget(5 + TOO_OLD, |n| told.push(n));
        assert!(told.is_empty());
        shelf.forget(6 + TOO_OLD, |n| told.push(n));
        assert_eq!(told, [1]);
        assert!(is_clean(&shelf));
    }

    #[test]
    fn a_full_shelf_drops_the_oldest() {
        let mut shelf = Shelf::new();
        for n in 0..PLACES {
            assert_eq!(shelf.put(n as Micros, key(7), n), None);
        }
        assert_eq!(shelf.put(99, key(8), 99), Some(0));
        assert_eq!(shelf.take(key(8)), Some((99, 99)));
    }
}
