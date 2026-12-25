//! What was pressed while the part that handles keys hung.
//!
//! The watchdog ends a process that hangs, and the kernel throws away what
//! nobody has read. But a keyboard that does nothing makes people press the
//! emergency keys, and they expect them to count. So shortly before the
//! watchdog would act, another thread reads all of it, tells the watchdog if
//! the emergency keys are among it, and ends the process itself.
//!
//! It needs a process that runs. One that is stopped, or gets no time from a
//! busy computer, is ended by the watchdog, and nobody has read its keys.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use keyrx_engine::{Key, Micros};

use crate::beat::{Beat, Sign};
use crate::emergency::Emergency;
use crate::os::KeyboardId;
use crate::platform::Platform;
use crate::say::say;
use crate::trial::Block;

/// Everything the loop has not read.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Unread {
    /// Keys that were down before all this.
    pub before: Vec<(KeyboardId, Key)>,
    /// In the order of the keyboard.
    pub keys: Vec<(KeyboardId, Key, bool)>,
    /// The system could not keep all of it.
    pub lost: bool,
}

impl Unread {
    /// Whether the plain keyboard has to stay. If a part is missing it does:
    /// somebody pressed a lot, and nobody can say what.
    #[must_use]
    pub fn asks_for_plain_keys(&self) -> bool {
        let mut emergency = Emergency::default();
        let before = self.before.iter().map(|&(id, key)| (id, key, true));
        let mut all = before.chain(self.keys.iter().copied());
        self.lost || all.any(|(id, key, press)| emergency.see(0, id, key, press))
    }
}

/// Reads the taken keyboards from another thread than the one that hangs.
pub trait LastLook: Send {
    /// Takes away what was not read. The process has to end after that.
    fn unread(&mut self) -> Unread;
}

/// No sign was given yet.
const NEVER: u64 = u64::MAX;

/// The sign of life, and when it was given.
struct Timed {
    beat: Box<dyn Beat>,
    since: Instant,
    at: Arc<AtomicU64>,
}

fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(NEVER)
}

impl Beat for Timed {
    fn beat(&mut self, now: Micros, sign: Sign) -> bool {
        let next = self.beat.next();
        let goes_on = self.beat.beat(now, sign);
        // Otherwise it was too early, and the watchdog heard nothing.
        if self.beat.next() != next {
            // The end has its own limit.
            let at = if sign.stopping {
                NEVER
            } else {
                micros(self.since.elapsed())
            };
            self.at.store(at, Ordering::Release);
        }
        goes_on
    }

    fn next(&self) -> Micros {
        self.beat.next()
    }
}

/// Returns a `beat` that is watched from now on.
///
/// # Errors
///
/// When the system gives no thread.
pub fn watch(
    look: Box<dyn LastLook>,
    beat: Box<dyn Beat>,
    freeze: Duration,
    platform: &'static dyn Platform,
) -> std::io::Result<Box<dyn Beat>> {
    let (since, at) = (Instant::now(), Arc::new(AtomicU64::new(NEVER)));
    let timed = Timed {
        beat,
        since,
        at: Arc::clone(&at),
    };
    let mut look = look;
    std::thread::Builder::new().spawn(move || {
        wait_for_silence(since, &at, freeze);
        if look.unread().asks_for_plain_keys() {
            let block = Some(Block::Emergency);
            // The other one belongs to the thread that hangs.
            if let Ok(mut last) = platform.beat(freeze) {
                let sign = Sign::default();
                last.beat(0, Sign { block, ..sign });
            }
        }
        say("the part that handles keys hangs, so the service ends itself");
        platform.end_at_once();
    })?;
    Ok(Box::new(timed))
}

/// Returns a little before the watchdog loses its patience.
///
/// A computer that was asleep, or has no time for this process, has none for
/// this thread either. Then the loop may be well. So this thread itself has to
/// have run for all of the last part.
fn wait_for_silence(since: Instant, at: &AtomicU64, freeze: Duration) {
    /// Steps of a 40th: from the half of the time to seven eighths of it.
    const STEPS: u32 = 15;
    let (mut heard, mut steps) = (NEVER, 0);
    loop {
        let now = at.load(Ordering::Acquire);
        if now != heard {
            (heard, steps) = (now, 0);
        }
        let silent = Duration::from_micros(micros(since.elapsed()).saturating_sub(heard));
        if heard == NEVER || silent < freeze / 2 {
            steps = 0;
            std::thread::sleep((freeze / 2).saturating_sub(silent).max(freeze / 40));
            continue;
        }
        if steps >= STEPS && silent >= freeze / 8 * 7 {
            return;
        }
        std::thread::sleep(freeze / 40);
        steps += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: KeyboardId = KeyboardId(1);
    const A: Key = Key(0);
    const CHORD: [Key; 3] = [Key(0x102), Key(0x103), Key(0x200)];

    fn all(press: bool) -> Vec<(KeyboardId, Key, bool)> {
        CHORD.map(|key| (ONE, key, press)).to_vec()
    }

    #[test]
    fn the_emergency_keys_count_and_nothing_else() {
        let unread = |before: &[Key], keys, lost| {
            let before = before.iter().map(|k| (ONE, *k)).collect();
            Unread { before, keys, lost }.asks_for_plain_keys()
        };
        assert!(unread(&[], [all(true), all(false)].concat(), false));
        let [left, right, escape] = CHORD;
        assert!(unread(&[left, right], vec![(ONE, escape, true)], false));
        assert!(!unread(&[left], vec![(ONE, escape, true)], false));
        assert!(!unread(&CHORD[..2], all(false), false));
        assert!(!unread(&[], vec![(ONE, A, true), (ONE, A, false)], false));
        assert!(unread(&[], Vec::new(), true), "nobody knows");
    }

    #[test]
    fn it_waits_as_long_as_there_are_signs() {
        let (since, at) = (Instant::now(), AtomicU64::new(NEVER));
        let freeze = Duration::from_millis(400);
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| wait_for_silence(since, &at, freeze));
            std::thread::sleep(freeze * 2);
            assert!(!waiting.is_finished(), "nothing has begun");
            for _ in 0..10 {
                at.store(micros(since.elapsed()), Ordering::Release);
                std::thread::sleep(freeze / 4);
                assert!(!waiting.is_finished());
            }
            let _ = waiting.join();
        });
        let last = Duration::from_micros(at.load(Ordering::Acquire));
        assert!(since.elapsed() - last >= freeze / 8 * 7);
    }
}
