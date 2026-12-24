// SPDX-License-Identifier: AGPL-3.0-or-later
//! The mark on keyrx's side, the same rules as `keyrx_mark.h`. It waits here
//! until `next/os-windows` exists and takes it over together with the test.
//! Run by check.sh: `rustc --test`.

const TAG: u32 = 0x4B58_0000;
const LAST_NUMBER: u32 = 0xFFFF;

/// The number of the keyboard, given by the driver for one start of Windows.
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

#[cfg(test)]
mod tests {
    use super::Mark;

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
