//! Where the hook thread and the loop meet.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use keyrx_engine::Micros;

use crate::caps::Caps;
use crate::drivers::Seen;
use crate::gate::{Gate, Verdict};
use crate::keys::{Place, Raw, CAPS_LOCK};
use crate::machine::{Pad, Press};
use crate::roster::{Roster, Slot};
use crate::sent::{Around, Event, Sender, SHIFTS};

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
    pub caps: Caps,
}

/// `dwExtraInfo` of everything keyrx sends: "KY". The driver writes "KX".
pub const OURS: usize = 0x4B59_0001;
/// The same for keys of the number pad. When Windows moves Shift for such a key,
/// that Shift says this, too, and so it is known.
pub const OURS_ON_THE_PAD: usize = 0x4B59_0004;
/// Of the key that asks whether the hook is there.
pub const QUESTION: usize = 0x4B59_0002;

/// Of the keys that ask for the release of `CapsLock`: [`crate::caps`].
pub const ASKS_FOR_RELEASE: usize = 0x4B59_0003;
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
    /// `ask` sends [`crate::caps::ASK_FOR_RELEASE`]. The hook sees these before `ask`
    /// returns, and no release can come earlier: Windows waits for the answer
    /// to this key.
    pub fn see(&self, raw: &Raw, now: impl FnOnce() -> Micros, ask: impl Fn()) -> Verdict {
        self.seen.fetch_add(1, Ordering::Release);
        if raw.injected && raw.extra == QUESTION {
            return Verdict::Stop;
        }
        self.caps.saw(raw);
        // Also the Ctrl that Windows makes up beside a right Alt of these.
        if raw.extra == ASKS_FOR_RELEASE {
            return Verdict::Stop;
        }
        if raw.injected && raw.extra == OURS && self.caps.is_too_much(raw) {
            return Verdict::Stop;
        }
        let is_past =
            |inner: &mut Inner| raw.late || inner.gate.is_past(inner.roster.slot_of(raw), raw);
        let is_late = raw.down && raw.is_no_program() && self.with(is_past) == Some(true);
        let raw = &Raw {
            late: is_late,
            ..*raw
        };
        if is_late {
            self.caps.went_past(raw);
        }
        // Sent by us it needs no release; pressed for others, neither.
        let is_wanted = |inner: &mut Inner| {
            let held = inner.gate.holds(CAPS_LOCK);
            let from = inner.roster.slot_of(raw);
            let begins =
                !raw.injected && raw.down && !raw.late && inner.gate.stops(from, CAPS_LOCK);
            (held || begins || raw.place() != CAPS_LOCK, held)
        };
        // A release is handled first: another keyboard may still hold the key.
        let by_number = raw.injected && raw.extra == OURS;
        let asks_after = raw.place() == CAPS_LOCK && !raw.down;
        let mut raw = *raw;
        if !asks_after
            && !is_late
            && matches!(self.with(is_wanted), Some((true, held)) if self.caps.must_ask(&raw, held))
        {
            ask();
            if !raw.injected {
                raw = self.caps.as_promised(&raw);
            }
        }
        let see = |inner: &mut Inner| {
            let at = now();
            if self.caps.breaks_off(&raw) {
                inner.gate.end(CAPS_LOCK, at);
            }
            let verdict = inner.see(&raw, at);
            (verdict, inner.gate.holds(CAPS_LOCK), at)
        };
        let (verdict, held, at) = self.with(see).unwrap_or((Verdict::Pass, false, 0));
        if asks_after && !by_number && self.caps.must_ask(&raw, held) {
            ask();
            if !self.caps.is_promised() {
                self.with(|inner| inner.gate.end(CAPS_LOCK, at));
            }
        }
        verdict
    }

    /// Raw Input says that the programs got this event of a keyboard. Returns
    /// whether that was news, so that the loop has something to do.
    pub fn went_by(&self, raw: &Raw, now: impl FnOnce() -> Micros) -> bool {
        let mut inner = self.lock();
        let (from, at) = (inner.roster.slot_of(raw), now());
        let is_news = inner.gate.went_by(from, raw, at);
        if !raw.down && !inner.gate.is_down(raw.place()) {
            self.caps.went_up(raw.place());
        }
        is_news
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

    /// Runs `send`, which gets the events for `presses`. Windows makes up a left Ctrl for
    /// `AltGr` meanwhile, and that has to pass.
    pub fn while_sending<T>(
        &self,
        presses: &[Press],
        pad: &impl Pad,
        send: impl FnOnce(&[Event]) -> T,
    ) -> T {
        const ALT_GR: Place = Place(0xE038);
        let alt = presses.iter().any(|p| p.place == ALT_GR);
        let up = presses.iter().filter(|p| !p.down).map(|p| p.place);
        let up: Vec<Place> = up.filter(|place| place.is_on_the_pad()).collect();
        let around = self.around(presses, pad);
        let is_plain = !alt && up.is_empty();
        let events = {
            let mut inner = self.lock();
            inner.gate.sends_alt = alt;
            inner.gate.sends_up.extend(up);
            inner.sender.events(presses, around)
        };
        let sent = send(&events);
        if !is_plain {
            let mut inner = self.lock();
            inner.gate.sends_alt = false;
            inner.gate.sends_up.clear();
        }
        sent
    }

    /// `NumLock` matters only beside a Shift, whoever holds it.
    fn around(&self, presses: &[Press], pad: &impl Pad) -> Around {
        if !presses.iter().any(|p| p.place.is_on_the_pad()) {
            return Around::default();
        }
        let shifts = pad.shifts();
        let comes = presses.iter().any(|p| SHIFTS.contains(&p.place));
        let by_hand = || {
            let inner = self.lock();
            SHIFTS.iter().any(|shift| inner.gate.holds(*shift))
        };
        let num_lock = (!shifts.is_empty() || comes || by_hand()) && pad.num_lock();
        Around { shifts, num_lock }
    }

    /// The layout of the window in front, looked at now and then: Windows does
    /// not tell when it changes. `None`: it cannot be read.
    pub fn layout_is(&self, japanese: Option<bool>, now: Micros) {
        if self.caps.layout_is(japanese) {
            self.lock().gate.end(CAPS_LOCK, now);
        }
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
