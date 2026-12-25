//! The sign of life of the worker, and when it must not give one.

use keyrx_engine::Micros;
use keyrx_host::beat::{letters, Beat, Sign};

/// What the sign of life needs from the process.
pub trait Pulse {
    /// Writes to the watchdog without waiting. `false`: nobody can read it.
    fn write(&mut self, bytes: [u8; 2]) -> bool;

    /// Asks the hook thread for a sign, and says when it last gave one.
    fn hook_thread(&mut self) -> Micros;

    /// A number that goes up as long as the watchdog runs.
    fn watchdog(&self) -> u32;
}

pub struct Life<P> {
    pulse: P,
    freeze: Micros,
    next: Micros,
    said: Option<Sign>,
    watchdog: (u32, Micros),
}

impl<P: Pulse> Life<P> {
    /// `freeze`: how long the watchdog waits for a sign.
    pub fn new(pulse: P, freeze: Micros, now: Micros) -> Self {
        let watchdog = (pulse.watchdog(), now);
        Self {
            pulse,
            freeze,
            next: 0,
            said: None,
            watchdog,
        }
    }
}

impl<P: Pulse> Beat for Life<P> {
    fn beat(&mut self, now: Micros, sign: Sign) -> bool {
        /// A watchdog that was stopped would not notice if this process froze.
        const LIMITS: Micros = 5;
        if now < self.next && self.said == Some(sign) {
            return true;
        }
        self.next = now.saturating_add(self.freeze / 4);
        let count = self.pulse.watchdog();
        if count != self.watchdog.0 {
            self.watchdog = (count, now);
        } else if now.saturating_sub(self.watchdog.1) > self.freeze * LIMITS {
            return false;
        }
        // Without its thread the hook holds up every key of the computer. Then
        // the loop is silent, too, and the watchdog ends both.
        let hook = self.pulse.hook_thread();
        if now.saturating_sub(hook) > self.freeze / 2 {
            return true;
        }
        self.said = Some(sign);
        self.pulse.write(letters(sign))
    }

    fn next(&self) -> Micros {
        self.next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        written: u32,
        hook: Micros,
        watchdog: u32,
        broken: bool,
    }

    impl Pulse for &mut Fake {
        fn write(&mut self, _: [u8; 2]) -> bool {
            self.written += 1;
            !self.broken
        }
        fn hook_thread(&mut self) -> Micros {
            self.hook
        }
        fn watchdog(&self) -> u32 {
            self.watchdog
        }
    }

    fn beat(fake: &mut Fake, at: &[Micros]) -> (Vec<bool>, u32) {
        let mut life = Life::new(&mut *fake, 2_000_000, 0);
        let beats = at.iter().map(|now| life.beat(*now, Sign::default()));
        (beats.collect(), fake.written)
    }

    #[test]
    fn it_says_so_four_times_within_the_limit() {
        let mut fake = Fake {
            hook: 1_000_000,
            ..Fake::default()
        };
        let times = [0, 100_000, 499_999, 500_000, 1_000_000, 1_500_000];
        assert_eq!(beat(&mut fake, &times), (vec![true; 6], 4));
    }

    #[test]
    fn a_hook_thread_that_hangs_makes_it_silent() {
        let mut fake = Fake::default();
        let times = [0, 500_000, 1_000_000, 1_500_000, 2_000_000];
        assert_eq!(beat(&mut fake, &times), (vec![true; 5], 3));
    }

    #[test]
    fn it_ends_without_a_watchdog_that_runs() {
        let mut fake = Fake {
            hook: Micros::MAX,
            ..Fake::default()
        };
        let times = [9_000_000, 10_000_000, 10_500_000];
        assert_eq!(beat(&mut fake, &times).0, [true, true, false]);
        fake.broken = true;
        assert_eq!(beat(&mut fake, &[0]).0, [false]);
    }
}
