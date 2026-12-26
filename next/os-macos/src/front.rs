//! Where the thread of the tap and the loop meet.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use keyrx_engine::Micros;

use crate::events::Raw;
use crate::gate::{Gate, Verdict};
use crate::keys::ALL_MODIFIERS;
use crate::roster::Roster;

#[derive(Debug, Default)]
pub struct Inner {
    pub gate: Gate,
    pub roster: Roster,
    /// Keyboards came or went.
    pub plugged: bool,
    /// Releases may have been missed.
    pub lost_sight: bool,
    /// Keys are hidden, so whatever still comes is not for keyrx.
    pub blind: bool,
}

impl Inner {
    fn see(&mut self, raw: &Raw, at: Micros) -> Verdict {
        if self.blind || raw.by_program {
            return Verdict::Pass;
        }
        let (from, meaning) = self.roster.from(raw.sender);
        self.gate.see(from, meaning, raw, at)
    }
}

/// Both sides hold the lock for a moment only: nothing is sent, asked or
/// decided meanwhile.
#[derive(Debug, Default)]
pub struct Front {
    inner: Mutex<Inner>,
    /// The modifiers that keyrx holds, for the clicks of the mouse.
    held: AtomicU64,
    /// A key passed that nobody looked at.
    missed: AtomicBool,
    /// How often macOS had switched the tap off.
    switched_off: AtomicU32,
}

/// The tap tries this often, then the key passes. A thread that has the lock
/// needs far less; this is for a thread that was stopped with it.
const TRIES: u32 = 2_000;

impl Front {
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if self.missed.swap(false, Ordering::AcqRel) {
            inner.lost_sight = true;
        }
        inner
    }

    fn soon<T>(&self, look: impl FnOnce(&mut Inner) -> T) -> Option<T> {
        for _ in 0..TRIES {
            match self.inner.try_lock() {
                Ok(mut inner) => return Some(look(&mut inner)),
                Err(TryLockError::Poisoned(inner)) => return Some(look(&mut inner.into_inner())),
                Err(TryLockError::WouldBlock) => std::thread::yield_now(),
            }
        }
        None
    }

    /// For the tap. `now` is asked with the lock, so the loop never sees a time
    /// before a key that is still missing.
    pub fn see(&self, raw: &Raw, now: impl FnOnce() -> Micros) -> Verdict {
        let verdict = self.soon(|inner| inner.see(raw, now()));
        verdict.unwrap_or_else(|| {
            // It may have been a release.
            self.missed.store(true, Ordering::Release);
            Verdict::Pass
        })
    }

    /// What an event that passes, such as a click, has to say about modifiers:
    /// those the programs know of, not those that were stopped.
    pub fn flags(&self, said: u64) -> u64 {
        let passing = self.soon(|inner| {
            let changes = inner.gate.is_taken() && !inner.blind;
            changes.then(|| inner.gate.passing())
        });
        let Some(passing) = passing.flatten() else {
            return said;
        };
        said & !ALL_MODIFIERS | passing | self.held.load(Ordering::Acquire)
    }

    pub fn hold(&self, flags: u64) {
        self.held.store(flags & ALL_MODIFIERS, Ordering::Release);
    }

    /// macOS switched the tap off, because it was slow or for a reason of its
    /// own. It is on again, but keys were missed.
    pub fn was_switched_off(&self) {
        self.switched_off.fetch_add(1, Ordering::Relaxed);
        self.lock().lost_sight = true;
    }

    #[must_use]
    pub fn times_switched_off(&self) -> u32 {
        self.switched_off.load(Ordering::Relaxed)
    }

    pub fn plugged(&self) {
        self.lock().plugged = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::What;

    #[test]
    fn a_key_that_nobody_could_look_at_is_told_to_the_loop() {
        let front = Front::default();
        let release = Raw {
            sender: 0,
            what: What::Key {
                code: 0,
                down: false,
                again: false,
            },
            flags: 0,
            layout: 0,
            by_program: false,
        };
        let busy = front.lock();
        assert_eq!(front.see(&release, || 0), Verdict::Pass);
        drop(busy);
        assert!(front.lock().lost_sight);
    }
}
