//! `CapsLock` on a Japanese layout, which does not tell its release.
//!
//! When it goes down with Shift, the layout makes an ordinary key of it and
//! does tell the release, unless Ctrl or Alt is down then (seen in Windows 11,
//! `docs/rebuild/29-windows-host.md`). It looks at what keyboards and programs
//! send, before any hook. So the hook asks for the release with [`ASK_FOR_RELEASE`]
//! and stops all of these keys: for everybody else nothing changes.
//!
//! The rule that keeps Ctrl from staying down: a `CapsLock` is only held while
//! the layout has promised its release. Without that it is a tap.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::front::OURS;
use crate::keys::{Place, Raw, CAPS_LOCK, VK_CAPITAL};
use crate::machine::Press;

const LEFT_SHIFT: Place = Place(0x2A);
/// Beside one of these the layout keeps the release for itself.
const HIDERS: [Place; 4] = [Place(0x1D), Place(0xE01D), Place(0x38), Place(0xE038)];

/// What asks for it.
pub const ASK_FOR_RELEASE: [Press; 7] = [
    press(HIDERS[0], false),
    press(HIDERS[1], false),
    press(HIDERS[2], false),
    press(HIDERS[3], false),
    press(LEFT_SHIFT, true),
    press(CAPS_LOCK, true),
    press(LEFT_SHIFT, false),
];

const JAPANESE: u8 = 1;
const OTHER: u8 = 2;
/// It was another one, but the window in front does not say.
const PERHAPS_OTHER: u8 = 3;

const fn press(place: Place, down: bool) -> Press {
    Press { place, down }
}

/// What the hook knows about it.
#[derive(Debug, Default)]
pub struct Caps {
    /// The layout will tell when it goes up.
    promised: AtomicBool,
    /// One bit for each of [`HIDERS`] that is down for the layout.
    down: AtomicU8,
    /// 0: not known.
    layout: AtomicU8,
    /// The last one that keyrx sent has no release, so the programs must not
    /// get one either.
    sent_as_a_tap: AtomicBool,
}

impl Caps {
    /// These are down while the hook begins to see keys.
    pub fn begins(&self, down: &[Place]) {
        down.iter().for_each(|place| self.moved(*place, true));
    }

    fn moved(&self, place: Place, down: bool) {
        if let Some(bit) = HIDERS.iter().position(|key| *key == place) {
            let bit = 1 << bit;
            if down {
                self.down.fetch_or(bit, Ordering::Relaxed);
            } else {
                self.down.fetch_and(!bit, Ordering::Relaxed);
            }
        }
    }

    /// Every event, also those that nobody else gets.
    pub fn saw(&self, raw: &Raw) {
        let place = raw.place();
        self.moved(place, raw.down);
        // A release that keyrx sends goes by number, and the layout does not
        // see it.
        let by_number = raw.injected && raw.extra == OURS && !raw.down;
        if place == CAPS_LOCK && !by_number {
            let tells = raw.down && !raw.has_no_release();
            if raw.down && !raw.injected && !tells {
                // Only a Japanese one says so.
                self.layout.store(JAPANESE, Ordering::Relaxed);
            }
            self.promised.store(tells, Ordering::Relaxed);
        }
    }

    /// This key is up, and the hook did not hear of it.
    pub fn went_up(&self, place: Place) {
        self.moved(place, false);
        if place == CAPS_LOCK {
            self.promised.store(false, Ordering::Relaxed);
        }
    }

    /// Whether the layout would keep the release of `CapsLock` for itself from this
    /// event on. Only a Japanese one does; it is looked at now and then, and
    /// [`Caps::layout_is`] ends what a change left open.
    fn hides(&self, raw: &Raw) -> bool {
        self.may_hide() && raw.down && HIDERS.contains(&raw.place())
    }

    fn may_hide(&self) -> bool {
        self.layout.load(Ordering::Relaxed) != OTHER
    }

    fn is_beside_one(&self) -> bool {
        self.down.load(Ordering::Relaxed) != 0
    }

    /// Windows did not wait for the hook at this event, so it would not stop what
    /// asks for the release either. One of [`HIDERS`] breaks the promise then.
    pub fn went_past(&self, raw: &Raw) {
        if self.hides(raw) {
            self.promised.store(false, Ordering::Relaxed);
        }
    }

    /// Whether the layout has to be asked at this event, after [`Caps::saw`].
    /// `held`: a press of it is stopped and not over.
    pub fn must_ask(&self, raw: &Raw, held: bool) -> bool {
        let promised = self.promised.load(Ordering::Relaxed);
        match raw.place() {
            CAPS_LOCK if raw.down => !promised || self.may_hide() && self.is_beside_one(),
            // Another keyboard can hold it, too, and the layout tells once.
            CAPS_LOCK => held,
            _ => self.hides(raw) && (held || promised),
        }
    }

    pub fn is_promised(&self) -> bool {
        self.promised.load(Ordering::Relaxed)
    }

    /// The layout was asked beside Ctrl or Alt and promised nothing: a press of
    /// it that is still open has to end now, for nobody will end it later.
    pub fn breaks_off(&self, raw: &Raw) -> bool {
        self.hides(raw) && !self.is_promised()
    }

    /// The window in front has this layout now; `true`: another one than before,
    /// and one of the two is Japanese. A release can be missed already, so
    /// nothing that was promised counts any more.
    /// `None`: it does not say.
    pub fn layout_is(&self, japanese: Option<bool>) -> bool {
        const ORDER: Ordering = Ordering::Relaxed;
        let Some(japanese) = japanese else {
            let _ = self
                .layout
                .compare_exchange(OTHER, PERHAPS_OTHER, ORDER, ORDER);
            return false;
        };
        let now = if japanese { JAPANESE } else { OTHER };
        let before = self.layout.swap(now, ORDER);
        let is_other = |layout| matches!(layout, OTHER | PERHAPS_OTHER);
        let is_new = before != 0 && is_other(before) == japanese;
        if is_new {
            self.promised.store(false, Ordering::Relaxed);
        }
        is_new
    }

    /// The event as if the layout had made an ordinary key of it.
    pub fn as_promised(&self, raw: &Raw) -> Raw {
        let vk = if raw.hides_its_release() && self.is_promised() {
            VK_CAPITAL
        } else {
            raw.vk
        };
        Raw { vk, ..*raw }
    }

    /// Whether the programs must not get this one, which keyrx sent.
    pub fn is_too_much(&self, raw: &Raw) -> bool {
        if raw.place() != CAPS_LOCK {
            return false;
        }
        if raw.down {
            let tap = raw.has_no_release();
            self.sent_as_a_tap.store(tap, Ordering::Relaxed);
        }
        !raw.down && self.sent_as_a_tap.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests;
