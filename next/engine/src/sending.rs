//! What goes out, and the modifiers that are not where the user holds them.
//!
//! A keyboard with [exact modifiers](crate::Block::with_exact_modifiers) lends
//! the modifiers of a combination to its keys: they stay down until another key
//! is pressed that does not want them, or no key is down any more. And a key
//! that is sent without Shift lifts the one that is held.

use alloc::vec::Vec;

use crate::keys::Did;
use crate::step::Step;
use crate::{Block, Decision, Emit, Key, Modifier, Observer};

/// Modifiers that are down, or up, for the last key only.
#[derive(Clone, Debug, Default)]
pub struct Borrowed {
    /// Down for a combination.
    lent: Vec<Key>,
    /// Held, but up for the computer.
    pub lifted: Vec<Key>,
}

impl<O: Observer> Step<'_, O> {
    fn is_exact(&self) -> bool {
        let block = self.engine.block(self.device);
        block.is_some_and(Block::exact_modifiers)
    }

    /// The modifiers that `keys` borrow, and the keys that stay theirs.
    fn split(&self, keys: &[Key]) -> (Vec<Key>, Vec<Key>) {
        if self.is_exact() && keys.iter().any(|k| !k.is_modifier()) {
            keys.iter().partition(|k| k.is_modifier())
        } else {
            (Vec::new(), keys.to_vec())
        }
    }

    /// Before a key goes down: of the borrowed modifiers exactly `wanted` are
    /// down, and every Shift that was lifted is back.
    pub fn want_modifiers(&mut self, wanted: &[Key]) {
        self.return_unwanted(wanted);
        self.put_shift_back();
        self.borrow_modifiers(wanted);
    }

    fn return_unwanted(&mut self, wanted: &[Key]) {
        for key in core::mem::take(&mut self.engine.borrowed.lent) {
            if wanted.contains(&key) {
                self.engine.borrowed.lent.push(key);
            } else {
                self.send(key, false);
            }
        }
    }

    fn borrow_modifiers(&mut self, wanted: &[Key]) {
        for &key in wanted {
            if !self.engine.borrowed.lent.contains(&key) {
                self.send(key, true);
                self.engine.borrowed.lent.push(key);
            }
        }
    }

    /// Nobody types: borrowed modifiers go up.
    pub fn give_back_at_rest(&mut self) {
        let keys = &self.engine.keys;
        if keys.down.is_empty() && !self.engine.borrowed.lent.is_empty() {
            self.want_modifiers(&[]);
        }
    }

    /// Presses `keys` together.
    pub fn press_keys(&mut self, keys: &[Key]) -> Did {
        let (lent, own) = self.split(keys);
        self.want_modifiers(&lent);
        let exact = self.is_exact();
        for &key in &own {
            if exact {
                self.press_anew(key);
            } else {
                self.send(key, true);
            }
        }
        Did::Keys(own)
    }

    /// Presses `keys` together, with every Shift up.
    pub fn press_unshifted(&mut self, keys: &[Key]) -> Did {
        // Consecutive unshifted keys can want different modifiers.
        // Exchange those without briefly putting Shift back down.
        let (lent, own) = self.split(keys);
        self.return_unwanted(&lent);
        let is_shift = |k: &Key| k.modifier() == Some(Modifier::Shift);
        let held: Vec<Key> = self.engine.held().filter(is_shift).collect();
        for key in held {
            self.engine.borrowed.lifted.push(key);
            self.emit(key, false);
        }
        self.borrow_modifiers(&lent);
        for &key in &own {
            self.press_anew(key);
        }
        Did::Unshifted(own)
    }

    /// Ends [`Step::press_unshifted`]. Shift stays up while another key needs it so.
    pub fn release_unshifted(&mut self, keys: &[Key]) {
        for &key in keys.iter().rev() {
            self.send(key, false);
        }
        let mut down = self.engine.keys.down.iter();
        if !self.engine.borrowed.lifted.is_empty()
            && !down.any(|d| matches!(d.did, Did::Unshifted(_)))
        {
            // Restore a held Shift only after returning the keys lent to
            // the unshifted combination. Ctrl+Shift can change layouts.
            self.want_modifiers(&[]);
        }
    }

    fn put_shift_back(&mut self) {
        for key in core::mem::take(&mut self.engine.borrowed.lifted) {
            self.emit(key, true);
        }
    }

    /// Types `keys` together and holds them. Modifiers alone are only tapped: a
    /// tap must not change the keys that follow.
    pub fn hold_tap(&mut self, keys: &[Key]) -> Did {
        if keys.iter().all(|k| k.is_modifier()) {
            self.type_keys(keys);
            return Did::Nothing;
        }
        let (lent, own) = self.split(keys);
        self.want_modifiers(&lent);
        for &key in &own {
            self.press_anew(key);
        }
        Did::Keys(own)
    }

    /// Down together and up again.
    pub fn type_keys(&mut self, keys: &[Key]) {
        if keys.is_empty() {
            return;
        }
        let (lent, own) = self.split(keys);
        self.want_modifiers(&lent);
        for &key in &own {
            self.press_anew(key);
        }
        for &key in own.iter().rev() {
            self.send(key, false);
        }
    }

    /// Down. A key that something else holds goes up first, or nothing would be
    /// typed. A modifier that is held does what it is for already.
    fn press_anew(&mut self, key: Key) {
        if key.is_modifier() || !self.engine.held.has(key) {
            return self.send(key, true);
        }
        self.typed = true;
        self.engine.held.press(key);
        self.note(Decision::Again { key });
        for press in [false, true] {
            self.emit(key, press);
        }
    }

    pub fn send(&mut self, key: Key, press: bool) {
        self.typed |= press && !key.is_modifier();
        let changes = if press {
            self.engine.held.press(key)
        } else {
            self.engine.held.release(key)
        };
        let lifted = &mut self.engine.borrowed.lifted;
        let up = lifted.iter().position(|&k| changes && k == key);
        if let Some(at) = up {
            // It is up already, and nobody wants it back.
            lifted.remove(at);
        }
        if changes && up.is_none() {
            self.emit(key, press);
        } else {
            self.note(Decision::Shared { key, press });
        }
    }

    fn emit(&mut self, key: Key, press: bool) {
        self.out.push(Emit { key, press });
        self.note(Decision::Sent { key, press });
    }
}
