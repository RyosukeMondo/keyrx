//! Safety layer 1: keys that always give the plain keyboard back.
//!
//! They are read from what the keyboards say, before any rule, so no
//! configuration can take them away: both Ctrl and Escape together, or Escape
//! held for five seconds without pressing anything else (for one hand, for
//! keyboards without a right Ctrl, and when another key is stuck). Not less:
//! games let you hold Escape for one to three seconds to skip something.

use keyrx_engine::{Key, Micros};

use crate::os::KeyboardId;

const ESCAPE: Key = Key(0x200);
const CHORD: [Key; 3] = [Key(0x102), Key(0x103), ESCAPE];

/// How long Escape has to be held.
pub const HOLD: Micros = 5_000_000;

/// Watches all keyboards together.
#[derive(Debug, Default)]
pub struct Emergency {
    down: Vec<(KeyboardId, Key)>,
    /// When Escape went down, if nothing was pressed since.
    alone: Option<(KeyboardId, Micros)>,
}

impl Emergency {
    /// Whether Escape had been held long enough at this time.
    #[must_use]
    pub fn is_due(&self, at: Micros) -> bool {
        self.deadline().is_some_and(|due| due <= at)
    }

    /// A key went down or up. `true` if the plain keyboard has to come back.
    pub fn see(&mut self, at: Micros, keyboard: KeyboardId, key: Key, press: bool) -> bool {
        let this = (keyboard, key);
        if !press {
            self.down.retain(|d| *d != this);
            if key == ESCAPE {
                self.alone = None;
            }
            return false;
        }
        self.alone = (key == ESCAPE).then_some((keyboard, at));
        if !self.down.contains(&this) {
            self.down.push(this);
        }
        let is_down = |key: &Key| self.down.iter().any(|(_, k)| k == key);
        CHORD.contains(&key) && CHORD.iter().all(is_down)
    }

    /// A key without a name was used, so Escape is not alone.
    pub const fn see_other(&mut self) {
        self.alone = None;
    }

    /// The other keyboards are not read any more.
    pub fn forget_unless(&mut self, is_read: impl Fn(KeyboardId) -> bool) {
        self.down.retain(|(keyboard, _)| is_read(*keyboard));
        self.alone = self.alone.filter(|(keyboard, _)| is_read(*keyboard));
    }

    /// When Escape will have been held long enough.
    #[must_use]
    pub fn deadline(&self) -> Option<Micros> {
        self.alone.map(|(_, since)| since.saturating_add(HOLD))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: KeyboardId = KeyboardId(1);
    const TWO: KeyboardId = KeyboardId(2);
    const A: Key = Key(0);

    #[test]
    fn the_chord_works_in_any_order_and_across_keyboards() {
        let [l, r, esc] = CHORD;
        for order in [[l, r, esc], [esc, l, r], [r, esc, l], [esc, r, l]] {
            let mut e = Emergency::default();
            let got = order.map(|key| e.see(0, if key == l { TWO } else { ONE }, key, true));
            assert_eq!(got, [false, false, true]);
        }
    }

    #[test]
    fn other_keys_do_not_complete_it_and_released_ones_do_not_count() {
        let [l, r, esc] = CHORD;
        let mut e = Emergency::default();
        assert!(!e.see(0, ONE, l, true) && !e.see(0, ONE, r, true));
        assert!(!e.see(0, ONE, A, true));
        assert!(!e.see(0, ONE, l, false));
        assert!(!e.see(0, ONE, esc, true));
        e.see(0, ONE, l, true);
        e.forget_unless(|id| id != ONE);
        assert!(!e.see(0, ONE, esc, true));
    }

    #[test]
    fn escape_alone_has_a_deadline_until_anything_else_happens() {
        let mut e = Emergency::default();
        e.see(5, ONE, ESCAPE, true);
        assert_eq!(e.deadline(), Some(5 + HOLD));
        e.see(6, TWO, A, true);
        assert_eq!(e.deadline(), None);
        e.see(7, TWO, A, false);
        assert_eq!(e.deadline(), None, "typing meanwhile means no emergency");
        e.see(8, ONE, ESCAPE, false);
        e.see(9, ONE, ESCAPE, true);
        e.see(10, ONE, ESCAPE, false);
        assert_eq!(e.deadline(), None);
        e.see(11, ONE, A, true);
        e.see(12, ONE, ESCAPE, true);
        assert_eq!(e.deadline(), Some(12 + HOLD), "a stuck key does not matter");
    }

    #[test]
    fn it_is_due_after_five_seconds() {
        let mut e = Emergency::default();
        assert!(!e.is_due(HOLD), "nothing is held");
        e.see(0, ONE, ESCAPE, true);
        assert!(!e.is_due(HOLD - 1) && e.is_due(HOLD));
        e.see_other();
        assert!(!e.is_due(HOLD));
    }

    #[test]
    fn only_the_keyboard_with_escape_matters_when_one_is_pulled_out() {
        let mut e = Emergency::default();
        e.see(0, TWO, A, true);
        e.see(1, ONE, ESCAPE, true);
        e.forget_unless(|id| id == ONE);
        assert_eq!(e.deadline(), Some(1 + HOLD));
        e.forget_unless(|id| id == TWO);
        assert_eq!(e.deadline(), None);
    }
}
