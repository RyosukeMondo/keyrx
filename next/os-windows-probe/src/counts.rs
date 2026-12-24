//! Counts, and nothing else: no list of strokes, no time of a stroke.

use crate::Micros;

/// The parts of a run that are counted apart: the check of each keyboard, then
/// the measurement of each.
pub const PHASES: usize = 4;
/// Keyboards with their own count; later ones share the last place.
pub const KEYBOARDS: usize = 4;
/// Upper ends of the groups of delays, in microseconds from the hook to Raw
/// Input. Below zero Raw Input was first. The last group has no end.
pub const EDGES: [i64; 12] = [
    -10_000, -5_000, -2_000, -1_000, -500, 0, 500, 1_000, 2_000, 5_000, 10_000, 20_000,
];

/// What is counted, as places in one row of numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// Windows called the hook.
    Called,
    /// Of these: sent by a program.
    Injected,
    /// Of the others: without a usable number of a key.
    Unusable,
    /// Usable, but the counts were busy too long.
    Busy,
    /// Let pass at once because the PC was late.
    NotHeld,
    /// Strokes of the hook that wait for Raw Input or found it.
    Strokes,
    /// Of these: Raw Input never told about them.
    Never,
    /// Messages of Raw Input.
    Raw,
    /// Of these: Windows named no keyboard, so a program sent the key.
    Nameless,
    /// Strokes Raw Input told about, per keyboard.
    RawOf(usize),
    /// Strokes both views saw, per group of delays.
    Delay(usize),
}

const SINGLE: usize = 9;
pub const CELLS: usize = SINGLE + KEYBOARDS + EDGES.len() + 1;

impl Cell {
    #[must_use]
    pub fn place(self) -> usize {
        match self {
            Self::Called => 0,
            Self::Injected => 1,
            Self::Unusable => 2,
            Self::Busy => 3,
            Self::NotHeld => 4,
            Self::Strokes => 5,
            Self::Never => 6,
            Self::Raw => 7,
            Self::Nameless => 8,
            Self::RawOf(keyboard) => SINGLE + keyboard.min(KEYBOARDS - 1),
            Self::Delay(group) => SINGLE + KEYBOARDS + group.min(EDGES.len()),
        }
    }

    /// The group of the time from the hook to Raw Input.
    #[must_use]
    pub fn delay(hook: Micros, raw: Micros) -> Self {
        let apart = i64::try_from(raw.abs_diff(hook)).unwrap_or(i64::MAX);
        let delay = if raw < hook { -apart } else { apart };
        let group = EDGES.iter().position(|end| delay <= *end);
        Self::Delay(group.unwrap_or(EDGES.len()))
    }
}

/// The counts of one phase at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts(pub [u32; CELLS]);

impl Default for Counts {
    fn default() -> Self {
        Self([0; CELLS])
    }
}

impl Counts {
    #[must_use]
    pub fn of(&self, cell: Cell) -> u32 {
        self.0.get(cell.place()).copied().unwrap_or(0)
    }

    /// Calls of the hook for keys a keyboard sent, with a usable number.
    #[must_use]
    pub fn physical(&self) -> u32 {
        let not = self.of(Cell::Injected) + self.of(Cell::Unusable);
        self.of(Cell::Called).saturating_sub(not)
    }

    /// Strokes Raw Input told about and named a keyboard for.
    #[must_use]
    pub fn named(&self) -> u32 {
        (0..KEYBOARDS).map(|k| self.of(Cell::RawOf(k))).sum()
    }

    /// Strokes both views saw.
    #[must_use]
    pub fn matched(&self) -> u32 {
        self.known_within(i64::MAX)
    }

    /// Strokes whose keyboard was known this many microseconds after the hook
    /// saw them. `limit` must be one of [`EDGES`] or more than all.
    #[must_use]
    pub fn known_within(&self, limit: i64) -> u32 {
        let ends = EDGES.iter().copied().chain([i64::MAX]);
        let groups = ends.enumerate().filter(|(_, end)| *end <= limit);
        groups.map(|(at, _)| self.of(Cell::Delay(at))).sum()
    }

    /// The keyboard most strokes came from.
    #[must_use]
    pub fn most_used(&self) -> Option<usize> {
        let count = |k: &usize| self.of(Cell::RawOf(*k));
        (0..KEYBOARDS).max_by_key(count).filter(|k| count(k) > 0)
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_delay_is_counted_in_its_group() {
        let mut counts = Counts::default();
        for raw in [19_400, 25_000, 25_001, 49_000] {
            counts.0[Cell::delay(20_000, raw).place()] += 1;
        }
        assert_eq!(counts.known_within(0), 1);
        assert_eq!(counts.known_within(5_000), 2);
        assert_eq!(counts.known_within(10_000), 3);
        assert_eq!(counts.matched(), 4);
    }

    #[test]
    fn every_cell_has_a_place_of_its_own() {
        use Cell::*;
        let single = [
            Called, Injected, Unusable, Busy, NotHeld, Strokes, Never, Raw, Nameless,
        ];
        let all = single
            .into_iter()
            .chain((0..KEYBOARDS).map(RawOf))
            .chain((0..=EDGES.len()).map(Delay));
        let places: Vec<usize> = all.map(Cell::place).collect();
        assert_eq!(places, (0..CELLS).collect::<Vec<_>>());
    }
}
