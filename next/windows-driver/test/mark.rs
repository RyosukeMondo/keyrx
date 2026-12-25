// SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
//! The mark on keyrx's side, the same rules as `keyrx_mark.h`. It waits here
//! until `next/os-windows` exists and takes it over together with the test.
//! Run by check.sh: `rustc --test`.

use std::collections::HashMap;

const TAG: u32 = 0x4B58_0000;
const LAST_NUMBER: u32 = 0xFFFF;

/// The number of the keyboard. It means something only while the interface that
/// carries it is there: see `Marked`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark(std::num::NonZeroU16);

impl Mark {
    /// Reads the hook's `dwExtraInfo`. Everything that is not exactly our
    /// mark is `None`; the caller refuses a sent key (`LLKHF_INJECTED`) first.
    #[must_use]
    pub fn read(extra: u64) -> Option<Self> {
        let low = u32::try_from(extra).ok()?;
        if low & !LAST_NUMBER != TAG {
            return None;
        }
        let number = u16::try_from(low & LAST_NUMBER).ok()?;
        std::num::NonZeroU16::new(number).map(Self)
    }

    #[must_use]
    pub fn number(self) -> u16 {
        self.0.get()
    }
}

/// The marked keyboards that are plugged in now. The one place that remembers a
/// number. It follows the driver's interfaces and nothing else, because after an
/// uninstall the driver counts from 1 again within the same start of Windows.
/// `K` is what keyrx knows about a keyboard.
#[derive(Debug)]
pub struct Marked<K> {
    by_interface: HashMap<String, (Mark, K)>,
}

impl<K> Default for Marked<K> {
    fn default() -> Self {
        Self { by_interface: HashMap::new() }
    }
}

impl<K> Marked<K> {
    /// An interface came, with the number just read from it. The same path may
    /// come again with another number; the new one counts. A number that no
    /// mark can have removes the entry.
    pub fn arrived(&mut self, interface: &str, number: u32, keyboard: K) {
        let path = interface.to_ascii_lowercase();
        let mark = u16::try_from(number).ok().and_then(std::num::NonZeroU16::new);
        match mark {
            Some(number) => self.by_interface.insert(path, (Mark(number), keyboard)),
            None => self.by_interface.remove(&path),
        };
    }

    pub fn left(&mut self, interface: &str) {
        self.by_interface.remove(&interface.to_ascii_lowercase());
    }

    /// The keyboard of a mark. `None` when nobody has the number, or two have:
    /// never a guess.
    #[must_use]
    pub fn keyboard(&self, mark: Mark) -> Option<&K> {
        let mut found = self.by_interface.values().filter(|(m, _)| *m == mark);
        let (_, keyboard) = found.next()?;
        found.next().is_none().then_some(keyboard)
    }
}

#[cfg(test)]
mod tests {
    use super::{Mark, Marked};

    fn mark(number: u64) -> Mark {
        Mark::read(0x4B58_0000 | number).unwrap()
    }

    #[test]
    fn a_number_that_returns_names_the_new_keyboard() {
        let mut marked = Marked::default();
        marked.arrived("USB#A", 1, "keypad");
        marked.left("usb#a"); // Windows does not keep the capitals
        assert_eq!(marked.keyboard(mark(1)), None);
        marked.arrived("USB#B", 1, "other");
        assert_eq!(marked.keyboard(mark(1)), Some(&"other"));
    }

    #[test]
    fn the_same_interface_with_a_new_number_forgets_the_old_one() {
        let mut marked = Marked::default();
        marked.arrived("USB#A", 7, "keypad");
        marked.arrived("USB#A", 1, "keypad");
        assert_eq!(marked.keyboard(mark(7)), None);
        assert_eq!(marked.keyboard(mark(1)), Some(&"keypad"));
        marked.arrived("USB#A", 0, "keypad");
        assert_eq!(marked.keyboard(mark(1)), None);
    }

    /// Possible for a moment when a removal is told late.
    #[test]
    fn two_keyboards_with_one_number_are_no_keyboard() {
        let mut marked = Marked::default();
        marked.arrived("USB#A", 1, "keypad");
        marked.arrived("USB#B", 1, "other");
        assert_eq!(marked.keyboard(mark(1)), None);
        marked.left("USB#A");
        assert_eq!(marked.keyboard(mark(1)), Some(&"other"));
    }

    fn value(word: &str) -> u64 {
        match word.strip_prefix("0x") {
            Some(hex) => u64::from_str_radix(hex, 16).unwrap(),
            None => word.parse().unwrap(),
        }
    }

    #[test]
    fn reads_every_vector_like_the_driver() {
        let mut checked = 0;
        for line in include_str!("mark-vectors.list").lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let (extra, number) = match words[..] {
                ["read", extra, number] => (value(extra), value(number)),
                // A mark the driver makes must read back as its number.
                ["mark", number, mark] if value(mark) != 0 => (value(mark), value(number)),
                _ => continue,
            };
            let got = Mark::read(extra).map_or(0, |m| u64::from(m.number()));
            assert_eq!(got, number, "{line}");
            checked += 1;
        }
        assert!(checked >= 19, "{checked}");
    }
}
