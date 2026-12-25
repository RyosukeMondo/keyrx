//! Where the hook thread and the loop meet.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use keyrx_engine::Micros;

use crate::drivers::Seen;
use crate::gate::{Gate, Sending, Verdict};
use crate::keys::{Place, Raw, CAPS_LOCK, VK_CAPITAL};
use crate::machine::Press;
use crate::roster::{Roster, Slot};
use crate::sent::{Event, Sender};

#[derive(Debug, Default)]
pub struct Inner {
    pub gate: Gate,
    pub roster: Roster,
    pub sender: Sender,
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
        self.sender = Sender::default();
        self.gate.forget();
        self.gate.list_changed(&gone, self.roster.rest());
        gone
    }

    fn see(&mut self, raw: &Raw, at: Micros) -> Verdict {
        let from = self.roster.slot_of(raw);
        let verdict = self.gate.see(from, raw, at);
        self.sender.saw(raw, verdict);
        verdict
    }
}

/// Both sides hold the lock for a moment only: nothing is sent, asked or
/// decided meanwhile.
#[derive(Debug, Default)]
pub struct Front {
    inner: Mutex<Inner>,
    /// How often the hook was called.
    seen: AtomicU64,
    /// Windows will tell when `CapsLock` goes up.
    promised: AtomicBool,
    /// The last `CapsLock` that keyrx sent has no release, so the programs must
    /// not get one either.
    sent_as_a_tap: AtomicBool,
}

/// `dwExtraInfo` of everything keyrx sends: "KY". The driver writes "KX".
pub const OURS: usize = 0x4B59_0001;
/// Of the key that asks whether the hook is there.
pub const QUESTION: usize = 0x4B59_0002;

/// Of the keys that ask for the release of `CapsLock`.
pub const ASKS_FOR_RELEASE: usize = 0x4B59_0003;
/// What asks for it. The Japanese layout makes an ordinary key of `CapsLock`
/// when it goes down with Shift, and tells its release unless Ctrl or Alt is
/// down then (seen in Windows 11, `docs/rebuild/29-windows-host.md`). It looks
/// at what keyboards and programs send, before any hook. The hook stops all of
/// these, so for everybody else nothing changes.
pub const ASK_FOR_RELEASE: [Press; 7] = [
    up(0x1D),
    up(0xE01D),
    up(0x38),
    up(0xE038),
    Press {
        place: LEFT_SHIFT,
        down: true,
    },
    Press {
        place: CAPS_LOCK,
        down: true,
    },
    up(0x2A),
];
const LEFT_SHIFT: Place = Place(0x2A);

const fn up(place: u16) -> Press {
    Press {
        place: Place(place),
        down: false,
    }
}

/// After this the layout keeps the release for itself.
fn breaks_the_promise(raw: &Raw) -> bool {
    match raw.place() {
        CAPS_LOCK => raw.hides_its_release(),
        Place(0x1D | 0xE01D | 0x38 | 0xE038) => raw.down,
        _ => false,
    }
}

/// The hook tries this often, then the key passes. A thread that has the lock
/// needs far less; this is for a thread that was stopped with it.
const TRIES: u32 = 2_000;

impl Front {
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// For the hook. `now` is asked with the lock, so the loop never sees a
    /// time before a key that is still missing.
    ///
    /// `ask` sends [`ASK_FOR_RELEASE`]. The hook sees these before `ask`
    /// returns, and no release can come earlier: Windows waits for the answer
    /// to this key.
    pub fn see(&self, raw: &Raw, now: impl FnOnce() -> Micros, ask: impl Fn()) -> Verdict {
        self.seen.fetch_add(1, Ordering::Release);
        if raw.injected && raw.extra == QUESTION {
            return Verdict::Stop;
        }
        if raw.injected && raw.extra == ASKS_FOR_RELEASE {
            if raw.down && raw.place() == CAPS_LOCK && !raw.has_no_release() {
                self.promised.store(true, Ordering::Release);
            }
            return Verdict::Stop;
        }
        let mut raw = *raw;
        // One layout for all keyboards and programs, so whoever pressed it.
        let is_needed = |inner: &mut Inner| {
            let from = inner.roster.slot_of(&raw);
            let begins = raw.hides_its_release() && !raw.injected;
            inner.gate.holds(CAPS_LOCK) || begins && inner.gate.stops(from, CAPS_LOCK)
        };
        if breaks_the_promise(&raw) && self.with(is_needed) == Some(true) {
            self.promised.store(false, Ordering::Release);
            ask();
            if raw.hides_its_release() && !raw.injected && self.promised.load(Ordering::Acquire) {
                raw.vk = VK_CAPITAL;
            }
        }
        if raw.injected && raw.extra == OURS && raw.place() == CAPS_LOCK {
            if raw.down {
                let tap = raw.has_no_release();
                self.sent_as_a_tap.store(tap, Ordering::Release);
            } else if self.sent_as_a_tap.load(Ordering::Acquire) {
                return Verdict::Stop;
            }
        }
        let told = !raw.injected && !raw.down && raw.place() == CAPS_LOCK;
        let see = |inner: &mut Inner| {
            let verdict = inner.see(&raw, now());
            (verdict, told && inner.gate.holds(CAPS_LOCK))
        };
        let (verdict, more) = self.with(see).unwrap_or((Verdict::Pass, false));
        // Another keyboard holds it, too, and the layout tells one release.
        if more {
            ask();
        }
        verdict
    }

    /// For the hook, which must not wait long.
    fn with<T>(&self, work: impl FnOnce(&mut Inner) -> T) -> Option<T> {
        for _ in 0..TRIES {
            match self.inner.try_lock() {
                Ok(mut inner) => return Some(work(&mut inner)),
                Err(TryLockError::Poisoned(inner)) => return Some(work(&mut inner.into_inner())),
                Err(TryLockError::WouldBlock) => std::thread::yield_now(),
            }
        }
        None
    }

    #[must_use]
    pub fn seen(&self) -> u64 {
        self.seen.load(Ordering::Acquire)
    }

    /// Runs `send`, which gets the events for `presses`. Windows makes up keys meanwhile, a
    /// left Ctrl for `AltGr` and Shift for the number pad, and these have to
    /// pass.
    pub fn while_sending<T>(&self, presses: &[Press], send: impl FnOnce(&[Event]) -> T) -> T {
        const ALT_GR: Place = Place(0xE038);
        let sending = Sending {
            alt: presses.iter().any(|p| p.place == ALT_GR),
            pad: presses.iter().any(|p| p.place.is_on_the_pad()),
        };
        let nothing = Sending::default();
        let events = {
            let mut inner = self.lock();
            inner.gate.sending = sending;
            inner.sender.events(presses)
        };
        let sent = send(&events);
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
