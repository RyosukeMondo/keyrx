//! The keyboards as the host sees them: each that is plugged in, and one for
//! keys of which macOS does not say where they come from.

use keyrx_host::os::{Keyboard, KeyboardId};

use crate::keys::Meaning;

/// One keyboard for the gate: the number of its [`KeyboardId`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot(pub u32);

pub const ALL: &str = "All keyboards";
pub const OTHERS: &str = "All other keyboards";

/// A keyboard that is plugged in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plugged {
    /// Its number in the registry of macOS. Events have it, too.
    pub sender: u64,
    /// The product, then all else it is known by.
    pub names: Vec<String>,
    pub meaning: Meaning,
}

#[derive(Debug)]
pub struct Roster {
    plugged: Vec<(Plugged, Slot)>,
    rest: Slot,
    next: u32,
    /// The latest key came without a sender although keyboards are known.
    unsure: bool,
}

impl Default for Roster {
    fn default() -> Self {
        Self {
            plugged: Vec::new(),
            rest: Slot(0),
            next: 1,
            unsure: false,
        }
    }
}

impl Roster {
    fn new_slot(&mut self) -> Slot {
        let slot = Slot(self.next);
        self.next = self.next.wrapping_add(1);
        slot
    }

    /// The keyboard of a key, and what its codes mean. One that cannot be known
    /// for certain counts to the others: rules for all keyboards still apply.
    pub fn from(&mut self, sender: u64) -> (Slot, Meaning) {
        let mut plugged = self.plugged.iter();
        let known = plugged.find(|(one, _)| one.sender == sender);
        self.unsure = known.is_none() && !self.plugged.is_empty();
        if let Some((one, slot)) = known {
            return (*slot, one.meaning);
        }
        // Only what is true for all of them.
        let all = |is: fn(&Meaning) -> bool| {
            !self.plugged.is_empty() && self.plugged.iter().all(|(one, _)| is(&one.meaning))
        };
        let meaning = Meaning {
            caps_is_borrowed: all(|m| m.caps_is_borrowed),
            pc: all(|m| m.pc),
            japanese_is_borrowed: all(|m| m.japanese_is_borrowed),
        };
        (self.rest, meaning)
    }

    /// The one for keys that belong to no known keyboard.
    #[must_use]
    pub const fn rest(&self) -> Slot {
        self.rest
    }

    /// The numbers in the registry of the keyboards for which `is` is true.
    pub fn senders(&self, is: impl Fn(Slot) -> bool) -> Vec<u64> {
        let of = self.plugged.iter().filter(|(_, slot)| is(*slot));
        of.map(|(one, _)| one.sender).collect()
    }

    /// Whether macOS did not say where the latest key came from.
    #[must_use]
    pub const fn is_unsure(&self) -> bool {
        self.unsure
    }

    /// Every keyboard gets a new number, as if all had been unplugged and
    /// plugged in again. Returns the old ones.
    pub fn renew(&mut self) -> Vec<Slot> {
        let mut old: Vec<_> = self.plugged.iter().map(|(_, slot)| *slot).collect();
        old.push(self.rest);
        self.rest = self.new_slot();
        for at in 0..self.plugged.len() {
            let slot = self.new_slot();
            if let Some((_, its)) = self.plugged.get_mut(at) {
                *its = slot;
            }
        }
        old
    }

    /// Other keyboards are there. Returns those that are gone.
    pub fn change(&mut self, now: Vec<Plugged>) -> Vec<Slot> {
        // The one for all gets another name then.
        let renamed = self.plugged.is_empty() != now.is_empty();
        let mut old = std::mem::take(&mut self.plugged);
        for new in now {
            let same = old.iter().position(|(one, _)| one.sender == new.sender);
            let slot = same.map(|at| old.swap_remove(at).1);
            let slot = slot.unwrap_or_else(|| self.new_slot());
            self.plugged.push((new, slot));
        }
        let mut gone: Vec<_> = old.into_iter().map(|(_, slot)| slot).collect();
        if renamed {
            gone.push(self.rest);
            self.rest = self.new_slot();
        }
        gone
    }

    #[must_use]
    pub fn keyboards(&self) -> Vec<Keyboard> {
        let mut said: Vec<String> = Vec::new();
        let mut all = Vec::new();
        for (one, slot) in &self.plugged {
            let name = one.names.first().cloned().unwrap_or_default();
            let same = said.iter().filter(|n| **n == name).count();
            said.push(name.clone());
            // `--device` asks for one of them by this name.
            let name = if same == 0 {
                name
            } else {
                format!("{name} ({})", same + 1)
            };
            all.push(keyboard(*slot, name, one.names.clone()));
        }
        // The one for others has no name that a pattern could fit.
        let rest = if all.is_empty() { ALL } else { OTHERS };
        all.push(keyboard(self.rest, rest.into(), Vec::new()));
        all
    }
}

fn keyboard(slot: Slot, name: String, names: Vec<String>) -> Keyboard {
    let id = KeyboardId(slot.0);
    Keyboard { id, name, names }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugged(sender: u64, name: &str) -> Plugged {
        Plugged {
            sender,
            names: vec![name.into(), format!("serial {sender}")],
            meaning: Meaning::default(),
        }
    }

    #[test]
    fn a_keyboard_keeps_its_number_as_long_as_it_is_there() {
        let mut roster = Roster::default();
        let (all, _) = roster.from(7);
        assert!(!roster.is_unsure(), "nothing else is known");
        assert_eq!(roster.change(vec![plugged(7, "A")]), [all]);
        let (seven, _) = roster.from(7);
        assert_eq!(roster.change(vec![plugged(8, "A"), plugged(7, "A")]), []);
        assert_eq!(roster.from(7).0, seven);
        assert_ne!(roster.from(8).0, seven);
        let names: Vec<_> = roster.keyboards().into_iter().map(|k| k.name).collect();
        assert_eq!(names, ["A", "A (2)", OTHERS]);
        assert_eq!(roster.change(vec![plugged(8, "A")]), [seven]);
        roster.from(99);
        assert!(roster.is_unsure());
    }
}
