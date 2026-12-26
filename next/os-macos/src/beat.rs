//! The sign of life of the worker, if its watchdog runs.

use keyrx_engine::Micros;
use keyrx_host::beat::{Beat, Sign};

/// A watchdog that was stopped would not notice if this process froze.
const LIMITS: Micros = 2;

/// Wraps the pipe to the watchdog. The pipe says when the watchdog is gone,
/// but on macOS not when it only stands still. So the watchdog counts.
pub struct Watched<B, C> {
    pipe: B,
    count: C,
    freeze: Micros,
    before: Option<(u32, Micros)>,
    asked: Micros,
}

impl<B: Beat, C: Fn() -> u32> Watched<B, C> {
    /// `freeze`: how long the watchdog waits for a sign.
    pub const fn new(pipe: B, count: C, freeze: Micros) -> Self {
        Self {
            pipe,
            count,
            freeze,
            before: None,
            asked: 0,
        }
    }
}

impl<B: Beat, C: Fn() -> u32> Beat for Watched<B, C> {
    fn beat(&mut self, now: Micros, sign: Sign) -> bool {
        let count = (self.count)();
        // Perhaps the whole computer stood still: nobody can be blamed then.
        let late = now.saturating_sub(self.asked) > self.freeze / 2;
        self.asked = now;
        match self.before {
            Some((before, since)) if before == count && !late => {
                if now.saturating_sub(since) > self.freeze * LIMITS {
                    return false;
                }
            }
            _ => self.before = Some((count, now)),
        }
        self.pipe.beat(now, sign)
    }

    fn next(&self) -> Micros {
        self.pipe.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyrx_host::beat::Unwatched;
    use std::cell::Cell;

    #[test]
    fn it_ends_without_a_watchdog_that_runs() {
        let count = Cell::new(0);
        let mut beat = Watched::new(Unwatched, || count.get(), 2_000_000);
        for half in 1..=20 {
            count.set(count.get() + 1);
            assert!(beat.beat(half * 500_000, Sign::default()));
        }
        let still = (21..).take_while(|half| beat.beat(half * 500_000, Sign::default()));
        assert_eq!(still.count(), 8);
    }

    #[test]
    fn a_computer_that_slept_blames_nobody() {
        let mut beat = Watched::new(Unwatched, || 0, 2_000_000);
        for at in [500_000, 1_000_000, 90_000_000, 90_500_000] {
            assert!(beat.beat(at, Sign::default()));
        }
    }
}
