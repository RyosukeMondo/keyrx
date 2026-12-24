//! Puts the two views of each stroke together while it happens and writes only
//! counts on the board.

use crate::board::Board;
use crate::code::Stroke;
use crate::counts::Cell;
use crate::shelf::Shelf;
use crate::Micros;

/// Number of a stroke in this run, from 1.
pub type Ticket = u64;

/// What is kept of a stroke of the hook until Raw Input tells about it.
#[derive(Clone, Copy)]
struct Hooked {
    ticket: Ticket,
    phase: usize,
}

pub struct Record {
    tickets: Ticket,
    hooked: Shelf<Hooked>,
    raw: Shelf<()>,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            tickets: 0,
            hooked: Shelf::new(),
            raw: Shelf::new(),
        }
    }
}

impl Record {
    /// The hook saw a stroke. Gives its ticket and whether its keyboard is
    /// known already.
    pub fn hook(
        &mut self,
        board: &Board,
        at: Micros,
        phase: usize,
        stroke: Stroke,
    ) -> (Ticket, bool) {
        self.forget(board, at);
        self.tickets += 1;
        let ticket = self.tickets;
        board.count(phase, Cell::Strokes);
        if let Some((raw_at, ())) = self.raw.take(stroke) {
            board.count(phase, Cell::delay(at, raw_at));
            return (ticket, true);
        }
        if let Some(lost) = self.hooked.put(at, stroke, Hooked { ticket, phase }) {
            board.count(lost.phase, Cell::Never);
        }
        (ticket, false)
    }

    /// Raw Input told about a stroke. Gives the ticket of the hook, if the
    /// hook saw it before.
    pub fn raw(&mut self, board: &Board, at: Micros, stroke: Stroke) -> Option<Ticket> {
        self.forget(board, at);
        let Some((hook_at, hooked)) = self.hooked.take(stroke) else {
            self.raw.put(at, stroke, ());
            return None;
        };
        board.count(hooked.phase, Cell::delay(hook_at, at));
        Some(hooked.ticket)
    }

    /// Overwrites strokes that are too old to be matched. Called with every
    /// stroke and ten times a second.
    pub fn forget(&mut self, board: &Board, now: Micros) {
        self.hooked
            .forget(now, |lost| board.count(lost.phase, Cell::Never));
        self.raw.forget(now, |()| {});
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::shelf::TOO_OLD;

    fn key(scan: u32) -> Stroke {
        Stroke::from_hook(scan, false, true).unwrap()
    }

    #[test]
    fn the_raw_view_finds_the_hook_in_order() {
        let (b, mut r) = (Board::default(), Record::default());
        assert_eq!(r.hook(&b, 1_000, 0, key(5)), (1, false));
        assert_eq!(r.hook(&b, 1_100, 0, key(6)), (2, false));
        assert_eq!(r.raw(&b, 1_400, key(6)), Some(2));
        assert_eq!(r.raw(&b, 1_500, key(5)), Some(1));
        assert_eq!(b.counts()[0].known_within(500), 2);
    }

    #[test]
    fn raw_input_may_be_first() {
        let (b, mut r) = (Board::default(), Record::default());
        assert_eq!(r.raw(&b, 900, key(5)), None);
        assert_eq!(r.hook(&b, 1_000, 1, key(5)), (1, true));
        assert_eq!(b.counts()[1].known_within(0), 1);
    }

    #[test]
    fn a_stroke_without_its_other_view_is_counted_as_never() {
        let (b, mut r) = (Board::default(), Record::default());
        r.hook(&b, 0, 1, key(5));
        assert_eq!(r.raw(&b, TOO_OLD + 1, key(5)), None);
        let counts = b.counts()[1];
        assert_eq!((counts.of(Cell::Never), counts.matched()), (1, 0));
    }
}
