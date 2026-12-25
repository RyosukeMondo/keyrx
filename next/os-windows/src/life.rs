//! The sign of life of the worker, and when it must not give one.

use keyrx_engine::Micros;
use keyrx_host::beat::{letters, Beat, Sign};

/// What the sign of life needs from the process.
pub trait Pulse {
    /// Writes to the watchdog without waiting. `false`: nobody can read it.
    fn write(&mut self, bytes: [u8; 2]) -> bool;

    /// Asks the hook thread for a sign of life. It never waits.
    fn ask_hook_thread(&mut self);

    /// When the hook thread last gave one.
    fn hook_thread(&self) -> Micros;

    /// The hook thread hangs: ends this process now.
    fn give_up(&mut self);

    /// The loop came near the limit; for trials.
    fn late(&self, _by: Micros) {}

    /// A number that goes up as long as the watchdog runs.
    fn watchdog(&self) -> u32;
}

pub struct Life<P> {
    pulse: P,
    freeze: Micros,
    next: Micros,
    said: Option<Sign>,
    /// When this was asked last.
    before: Micros,
    /// The oldest question to the hook thread without an answer.
    asked: Option<Micros>,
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
            before: now,
            asked: None,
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
        let late = now.saturating_sub(self.before);
        self.before = now;
        if late > self.freeze / 2 {
            // Perhaps the whole computer slept: nobody can be blamed for that.
            self.pulse.late(late);
            self.asked = None;
            self.watchdog.1 = now;
        }
        let count = self.pulse.watchdog();
        if count != self.watchdog.0 {
            self.watchdog = (count, now);
        } else if now.saturating_sub(self.watchdog.1) > self.freeze * LIMITS {
            return false;
        }
        let sign_at = self.pulse.hook_thread();
        self.asked = self.asked.filter(|asked| sign_at < *asked);
        // Without its thread the hook holds up every key of the computer.
        let asked = *self.asked.get_or_insert(now);
        if now.saturating_sub(asked) > self.freeze / 2 {
            self.pulse.give_up();
            return false;
        }
        self.pulse.ask_hook_thread();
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
        /// The hook thread answers at once.
        answers: bool,
        asked: u32,
        watchdog: u32,
        broken: bool,
        gave_up: bool,
    }

    impl Pulse for &mut Fake {
        fn write(&mut self, _: [u8; 2]) -> bool {
            self.written += 1;
            !self.broken
        }
        fn ask_hook_thread(&mut self) {
            self.asked += 1;
        }
        fn hook_thread(&self) -> Micros {
            if self.answers {
                Micros::MAX
            } else {
                0
            }
        }
        fn give_up(&mut self) {
            self.gave_up = true;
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

    fn healthy() -> Fake {
        Fake {
            answers: true,
            ..Fake::default()
        }
    }

    #[test]
    fn it_says_so_four_times_within_the_limit() {
        let mut fake = healthy();
        let times = [0, 100_000, 499_999, 500_000, 1_000_000, 1_500_000];
        assert_eq!(beat(&mut fake, &times), (vec![true; 6], 4));
        assert_eq!(fake.asked, 4);
    }

    #[test]
    fn a_hook_thread_that_hangs_ends_it() {
        let mut fake = Fake::default();
        let times = [500_000, 1_000_000, 1_500_000, 2_000_000];
        assert_eq!(beat(&mut fake, &times), (vec![true, true, true, false], 3));
        assert!(fake.gave_up);
    }

    /// The computer slept, or had no time for this process.
    #[test]
    fn a_late_loop_blames_nobody() {
        let mut fake = Fake::default();
        assert_eq!(beat(&mut fake, &[500_000, 99_000_000]).0, [true, true]);
        assert!(!fake.gave_up);
    }

    #[test]
    fn it_ends_without_a_watchdog_that_runs() {
        let mut fake = healthy();
        let times: Vec<_> = (1..=21).map(|half| half * 500_000).collect();
        let (beats, _) = beat(&mut fake, &times);
        assert_eq!(beats.iter().position(|alive| !alive), Some(20));
        fake.broken = true;
        assert_eq!(beat(&mut fake, &[0]).0, [false]);
    }
}
