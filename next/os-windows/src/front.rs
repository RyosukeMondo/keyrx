//! Where the hook thread and the loop meet.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use keyrx_engine::Micros;

use crate::drivers::Seen;
use crate::gate::{Gate, Sending, Verdict};
use crate::keys::{Place, Raw};
use crate::machine::Press;
use crate::roster::{Roster, Slot};

#[derive(Debug, Default)]
pub struct Inner {
    pub gate: Gate,
    pub roster: Roster,
    /// What the drivers say now, if that changed.
    pub seen: Option<Seen>,
    /// Releases may have been missed.
    pub lost_sight: bool,
    /// The window in front belongs to an administrator.
    pub blind: bool,
}

impl Inner {
    /// The drivers have another list. Returns the keyboards that are gone.
    pub fn change(&mut self, seen: &Seen) -> Vec<Slot> {
        let gone = self.roster.change(seen.marked.clone());
        self.gate.list_changed(&gone, self.roster.rest());
        gone
    }

    /// Releases were missed: nothing is known any more, and every keyboard gets
    /// a new number. Returns the old ones.
    pub fn renew(&mut self) -> Vec<Slot> {
        let gone = self.roster.renew();
        self.gate.forget();
        self.gate.list_changed(&gone, self.roster.rest());
        gone
    }

    fn see(&mut self, raw: &Raw, at: Micros) -> Verdict {
        let from = self.roster.slot_of(raw);
        self.gate.see(from, raw, at)
    }
}

/// Both sides hold the lock for a moment only: nothing is sent, asked or
/// decided meanwhile.
#[derive(Debug, Default)]
pub struct Front {
    inner: Mutex<Inner>,
    /// How often the hook was called.
    seen: AtomicU64,
}

/// `dwExtraInfo` of everything keyrx sends: "KY". The driver writes "KX".
pub const OURS: usize = 0x4B59_0001;
/// Of the key that asks whether the hook is there.
pub const QUESTION: usize = 0x4B59_0002;

/// The hook tries this often, then the key passes. A thread that has the lock
/// needs far less; this is for a thread that was stopped with it.
const TRIES: u32 = 2_000;

impl Front {
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// For the hook. `now` is asked with the lock, so the loop never sees a
    /// time before a key that is still missing.
    pub fn see(&self, raw: &Raw, now: impl FnOnce() -> Micros) -> Verdict {
        self.seen.fetch_add(1, Ordering::Release);
        if raw.injected && raw.extra == QUESTION {
            return Verdict::Stop;
        }
        for _ in 0..TRIES {
            match self.inner.try_lock() {
                Ok(mut inner) => return inner.see(raw, now()),
                Err(TryLockError::Poisoned(inner)) => return inner.into_inner().see(raw, now()),
                Err(TryLockError::WouldBlock) => std::thread::yield_now(),
            }
        }
        Verdict::Pass
    }

    #[must_use]
    pub fn seen(&self) -> u64 {
        self.seen.load(Ordering::Acquire)
    }

    /// Runs `send`, which sends `presses`. Windows makes up keys meanwhile, a
    /// left Ctrl for `AltGr` and Shift for the number pad, and these have to
    /// pass.
    pub fn while_sending<T>(&self, presses: &[Press], send: impl FnOnce() -> T) -> T {
        const ALT_GR: Place = Place(0xE038);
        let sending = Sending {
            alt: presses.iter().any(|p| p.place == ALT_GR),
            pad: presses.iter().any(|p| p.place.is_on_the_pad()),
        };
        let nothing = Sending::default();
        if sending != nothing {
            self.lock().gate.sending = sending;
        }
        let sent = send();
        if sending != nothing {
            self.lock().gate.sending = nothing;
        }
        sent
    }

    /// Something happened that the hook did not see: another desktop, sleep,
    /// a window of an administrator.
    pub fn out_of_sight(&self, blind: bool) {
        let mut inner = self.lock();
        inner.lost_sight = true;
        inner.blind = blind;
    }

    /// Keyboards came or went, or the drivers say something else about them.
    pub fn drivers_say(&self, seen: Seen) {
        self.lock().seen = Some(seen);
    }
}
