//! Counts, and nothing else: no list of strokes, no time of a stroke.

use crate::Micros;

/// Upper ends of the groups of delays, in microseconds from the hook to Raw
/// Input. Below zero Raw Input was first. The last group has no end.
pub const EDGES: [i64; 12] = [
    -10_000, -5_000, -2_000, -1_000, -500, 0, 500, 1_000, 2_000, 5_000, 10_000, 20_000,
];
/// Keyboards with their own count; later ones share the last place.
pub const KEYBOARDS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub strokes: u32,
    /// Raw Input never told about these.
    pub never: u32,
    pub delays: [u32; EDGES.len() + 1],
    pub by_keyboard: [u32; KEYBOARDS],
    /// Not among `strokes`: passed at once because the PC was late.
    pub not_held: u32,
}

impl Tally {
    pub fn met(&mut self, hook: Micros, raw: Micros, keyboard: usize) {
        let apart = i64::try_from(raw.abs_diff(hook)).unwrap_or(i64::MAX);
        let delay = if raw < hook { -apart } else { apart };
        let group = EDGES.iter().position(|end| delay <= *end);
        if let Some(count) = self.delays.get_mut(group.unwrap_or(EDGES.len())) {
            *count += 1;
        }
        if let Some(count) = self.by_keyboard.get_mut(keyboard.min(KEYBOARDS - 1)) {
            *count += 1;
        }
    }

    /// Strokes whose keyboard was known this many microseconds after the hook
    /// saw them. `limit` must be one of [`EDGES`].
    #[must_use]
    pub fn known_within(&self, limit: i64) -> u32 {
        let groups = EDGES.iter().zip(self.delays);
        groups.filter(|(end, _)| **end <= limit).map(|g| g.1).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delay_is_counted_in_its_group() {
        let mut tally = Tally::default();
        tally.met(20_000, 20_000 - 600, 0);
        tally.met(20_000, 20_000 + 5_000, 1);
        tally.met(20_000, 20_000 + 5_001, 9);
        tally.met(20_000, 20_000 + 29_000, 1);
        assert_eq!(tally.known_within(0), 1);
        assert_eq!(tally.known_within(5_000), 2);
        assert_eq!(tally.known_within(10_000), 3);
        assert_eq!(tally.delays.iter().sum::<u32>(), 4);
        assert_eq!(tally.by_keyboard, [1, 2, 0, 1]);
    }
}
