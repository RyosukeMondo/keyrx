//! A Windows that does not wait for the hooks, and Raw Input, which tells of the
//! keys that no hook stopped (`docs/rebuild/29-windows-host.md`).

use super::Pc;
use crate::keys::Raw;

impl Pc {
    /// Windows does not wait for the hooks any more: the programs get each key,
    /// and keyrx hears of it later or not at all (seen in Windows 11).
    pub fn slow(&self, on: bool) {
        self.world().slow = on;
    }

    /// The same, but it lost its patience sooner than keyrx believes: a small
    /// `LowLevelHooksTimeout` in the registry.
    pub fn impatient(&self, on: bool) {
        self.world().impatient = on;
    }

    /// Raw Input is always this many keys behind.
    pub fn tells_after(&self, keys: usize) {
        self.world().tells_after = keys;
        self.tell_the_rest(keys);
    }

    pub(super) fn tell(&self, raw: &Raw, by_hand: bool) {
        let mut world = self.world();
        let is_there = world.hooked && !world.locked && !world.elevated;
        if by_hand && is_there {
            world.told_later.push_back(*raw);
        }
        let after = world.tells_after;
        drop(world);
        self.tell_the_rest(after);
    }

    pub(super) fn tell_the_rest(&self, after: usize) {
        loop {
            let (next, now) = {
                let mut world = self.world();
                let is_due = world.told_later.len() > after;
                let next = is_due.then(|| world.told_later.pop_front()).flatten();
                (next, world.now)
            };
            let Some(raw) = next else { return };
            self.front.went_by(&raw, || now);
        }
    }
}
