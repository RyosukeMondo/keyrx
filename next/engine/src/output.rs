//! What the computer currently sees as held down.

use alloc::vec::Vec;

use crate::Key;

/// Counts who holds each output key, so that a key two sources hold is only
/// released when both let go.
#[derive(Clone, Debug, Default)]
pub struct Held(Vec<(Key, u16)>);

impl Held {
    /// Counts one more holder; `true` if the key goes down now.
    pub fn press(&mut self, key: Key) -> bool {
        if let Some((_, count)) = self.0.iter_mut().find(|(k, _)| *k == key) {
            *count = count.saturating_add(1);
            return false;
        }
        self.0.push((key, 1));
        true
    }

    /// Counts one holder less; `true` if the key goes up now. A key nobody
    /// is known to hold goes up too: it was down before the engine started.
    pub fn release(&mut self, key: Key) -> bool {
        let Some(at) = self.0.iter().position(|(k, _)| *k == key) else {
            return true;
        };
        match self.0.get_mut(at) {
            Some((_, count)) if *count > 1 => {
                *count -= 1;
                false
            }
            _ => {
                self.0.remove(at);
                true
            }
        }
    }

    /// Whether something holds `key`.
    pub fn has(&self, key: Key) -> bool {
        self.keys().any(|held| held == key)
    }

    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.0.iter().map(|&(key, _)| key)
    }
}
