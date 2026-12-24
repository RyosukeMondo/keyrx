//! Decides whether the hook may hold a key back. While it does, the keyboard
//! and mouse of the whole PC wait, so it gives up at the first sign of trouble.

use crate::Micros;

/// The longest the hook holds a key back. Windows itself gives up on a hook
/// after 300 ms, or after 1,000 ms at most.
pub const LONGEST_WAIT: Micros = 10_000;
const _: () = assert!(LONGEST_WAIT <= 20_000);

/// Keys that reach the hook this late are queueing up. The clock Windows
/// stamps keys with moves in steps of 16 ms.
const LATE_MS: u32 = 60;
/// A wait this long means the PC is too busy to keep to the limit.
const OVERRUN: Micros = 3 * LONGEST_WAIT;
const TROUBLES: u8 = 3;

#[derive(Default)]
pub struct Brake {
    troubles: u8,
}

impl Brake {
    /// `late_ms`: from the key to the call of the hook.
    pub fn may_wait(&mut self, late_ms: u32) -> bool {
        let late = late_ms > LATE_MS;
        if late {
            self.trouble();
        }
        !late && !self.gave_up()
    }

    pub fn waited(&mut self, time: Micros) {
        if time > OVERRUN {
            self.trouble();
        }
    }

    /// For the rest of the run no key is held back.
    #[must_use]
    pub fn gave_up(&self) -> bool {
        self.troubles >= TROUBLES
    }

    fn trouble(&mut self) {
        self.troubles = self.troubles.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_key_is_not_held_back() {
        let mut brake = Brake::default();
        assert!(brake.may_wait(LATE_MS));
        assert!(!brake.may_wait(LATE_MS + 1));
        assert!(brake.may_wait(0));
    }

    #[test]
    fn after_three_troubles_no_key_is_held_back_again() {
        let mut brake = Brake::default();
        brake.waited(OVERRUN);
        brake.waited(OVERRUN + 1);
        brake.may_wait(LATE_MS + 1);
        assert!(brake.may_wait(0));
        brake.waited(OVERRUN + 1);
        assert!(brake.gave_up());
        assert!(!brake.may_wait(0));
    }
}
