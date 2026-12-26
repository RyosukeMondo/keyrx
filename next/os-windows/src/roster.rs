//! The keyboards as the host sees them: those a driver marks, and one for the
//! keys of all others. Without a driver there is only that one.

use keyrx_host::os::{Keyboard, KeyboardId};

use crate::keys::Raw;
use crate::marks::{from, From, Marked};

/// One keyboard for the gate: the number of its [`KeyboardId`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot(pub u32);

/// The names of the one for all others, without a driver and with one.
pub const ALL: &str = "All keyboards";
pub const OTHERS: &str = "All other keyboards";

#[derive(Debug)]
pub struct Roster {
    marked: Vec<Marked>,
    /// Of `marked`, in the same order.
    slots: Vec<Slot>,
    rest: Slot,
    next: u32,
}

impl Default for Roster {
    fn default() -> Self {
        Self {
            marked: Vec::new(),
            slots: Vec::new(),
            rest: Slot(0),
            next: 1,
        }
    }
}

impl Roster {
    fn new_slot(&mut self) -> Slot {
        let slot = Slot(self.next);
        self.next = self.next.wrapping_add(1);
        slot
    }

    /// The keyboard of a key. One that cannot be known for certain counts to
    /// the others: rules for all keyboards still apply to it.
    #[must_use]
    pub fn slot_of(&self, raw: &Raw) -> Slot {
        let known = match from(raw.extra, raw.injected, &self.marked) {
            From::Keyboard(at) => self.slots.get(at),
            From::NoMark | From::NotSure => None,
        };
        *known.unwrap_or(&self.rest)
    }

    /// The one for keys without a mark.
    #[must_use]
    pub fn rest(&self) -> Slot {
        self.rest
    }

    /// Every keyboard gets a new number, as if all had been unplugged and
    /// plugged in again. Returns the old ones.
    pub fn renew(&mut self) -> Vec<Slot> {
        let mut old = std::mem::take(&mut self.slots);
        old.push(self.rest);
        self.rest = self.new_slot();
        self.slots = (0..self.marked.len()).map(|_| self.new_slot()).collect();
        old
    }

    /// The drivers have another list. Returns the keyboards that are gone.
    pub fn change(&mut self, marked: Vec<Marked>) -> Vec<Slot> {
        // The one for all gets another name then, and other keys.
        if self.marked.is_empty() != marked.is_empty() {
            self.marked = marked;
            return self.renew();
        }
        let mut old: Vec<_> = self.marked.drain(..).zip(self.slots.drain(..)).collect();
        for new in marked {
            let same = old.iter().position(|(before, _)| *before == new);
            let slot = same.map(|at| old.swap_remove(at).1);
            let slot = slot.unwrap_or_else(|| self.new_slot());
            self.marked.push(new);
            self.slots.push(slot);
        }
        old.into_iter().map(|(_, slot)| slot).collect()
    }

    #[must_use]
    pub fn keyboards(&self) -> Vec<Keyboard> {
        let marked = self.marked.iter().zip(&self.slots);
        let marked = marked.map(|(marked, slot)| {
            let name = marked.names.first().cloned().unwrap_or_default();
            // Nobody knows which of them a key is from, so no pattern fits.
            let (name, names) = if self.is_shared(marked) {
                let number = marked.number;
                (
                    format!("{name} (not sure: number {number:04X} twice)"),
                    Vec::new(),
                )
            } else {
                (name, marked.names.clone())
            };
            keyboard(*slot, name, names)
        });
        let rest = if self.marked.is_empty() { ALL } else { OTHERS };
        let rest = keyboard(self.rest, rest.to_owned(), Vec::new());
        marked.chain([rest]).collect()
    }

    fn is_shared(&self, one: &Marked) -> bool {
        let same = |m: &&Marked| (m.by, m.number) == (one.by, one.number);
        self.marked.iter().filter(same).count() > 1
    }

    /// The keyboards that share a number with another one.
    pub fn shared(&self) -> impl Iterator<Item = &Marked> {
        self.marked.iter().filter(|one| self.is_shared(one))
    }

    #[must_use]
    pub fn has_marks(&self) -> bool {
        !self.marked.is_empty()
    }
}

/// The one for others has no name that a pattern could fit, so only rules for
/// every keyboard apply.
fn keyboard(slot: Slot, name: String, names: Vec<String>) -> Keyboard {
    let id = KeyboardId(slot.0);
    Keyboard { id, name, names }
}
