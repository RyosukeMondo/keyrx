//! Keys that macOS does not tell properly, and how they are borrowed a code.
//!
//! - `CapsLock` never says how long it is held, and it switches its lamp before
//!   any program is asked.
//! - 変換, 無変換 and カタカナひらがな of a Japanese PC keyboard have no code:
//!   macOS throws them away (`DEADKEY` in Apple's `Cosmo_USB2ADB.c`).
//!
//! macOS can give a key of a keyboard the meaning of another one before all
//! this (`UserKeyMapping`, what `hidutil` sets; Apple's Technical Note TN2450).
//! No right is needed, and it ends when the computer starts anew. So these keys
//! come as F17 to F20 while keyrx has the keyboard. Nothing is kept anywhere:
//! what is ours is known by what it says.

use crate::keys::Meaning;

/// A key as keyboards say it: page 7 of the USB HID usage tables.
const KEYBOARD: u64 = 0x7_0000_0000;

/// From, to.
pub type Pair = (u64, u64);

const fn pair(from: u64, to: u64) -> Pair {
    (KEYBOARD | from, KEYBOARD | to)
}

/// `CapsLock` as F20: no keyboard of Apple has that key.
const CAPS: Pair = pair(0x39, 0x6F);
/// 変換 as F19, 無変換 as F18, カタカナひらがな as F17.
const JAPANESE: [Pair; 3] = [pair(0x8A, 0x6E), pair(0x8B, 0x6D), pair(0x88, 0x6C)];

fn is_ours(pair: &Pair) -> bool {
    *pair == CAPS || JAPANESE.contains(pair)
}

/// What is set for one keyboard now.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Mapped {
    /// `UserKeyMapping`.
    pub pairs: Vec<Pair>,
    /// Keys that the user gave another meaning in the System Settings
    /// ("Modifier Keys").
    pub modifiers: Vec<u64>,
}

/// What to set while keyrx has the keyboard, and what its codes mean then. What
/// the user has set for a key stays: keyrx then sees the key it was made into.
#[must_use]
pub fn borrowed(now: &Mapped, pc: bool) -> (Vec<Pair>, Meaning) {
    let mut pairs = returned(now);
    let free = |pairs: &[Pair], (from, to): Pair| {
        let is_used = |pair: &Pair| pair.0 == from || pair.0 == to || pair.1 == to;
        !pairs.iter().any(is_used) && !now.modifiers.contains(&from)
    };
    let caps_is_borrowed = free(&pairs, CAPS);
    let japanese_is_borrowed = pc && JAPANESE.iter().all(|pair| free(&pairs, *pair));
    if caps_is_borrowed {
        pairs.push(CAPS);
    }
    if japanese_is_borrowed {
        pairs.extend(JAPANESE);
    }
    let meaning = Meaning {
        caps_is_borrowed,
        pc,
        japanese_is_borrowed,
    };
    (pairs, meaning)
}

/// What to set when it is given back, also after a keyrx that was killed.
#[must_use]
pub fn returned(now: &Mapped) -> Vec<Pair> {
    let theirs = now.pairs.iter().filter(|pair| !is_ours(pair));
    theirs.copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_borrowed_goes_back_and_what_the_user_set_stays() {
        let theirs = vec![pair(0x64, 0x35)];
        let before = Mapped {
            pairs: theirs.clone(),
            modifiers: Vec::new(),
        };
        for pc in [false, true] {
            let (pairs, meaning) = borrowed(&before, pc);
            assert_eq!(pairs.len(), if pc { 5 } else { 2 });
            assert!(meaning.caps_is_borrowed && meaning.japanese_is_borrowed == pc);
            let now = Mapped {
                pairs: pairs.clone(),
                ..before.clone()
            };
            assert_eq!(returned(&now), theirs);
            assert_eq!(borrowed(&now, pc).0, pairs, "twice is once");
        }
    }

    #[test]
    fn a_key_that_the_user_changed_is_left_alone() {
        let own = Mapped {
            pairs: vec![pair(0x39, 0x29)],
            modifiers: Vec::new(),
        };
        let (pairs, meaning) = borrowed(&own, false);
        assert_eq!((pairs, meaning.caps_is_borrowed), (own.pairs, false));
        let settings = Mapped {
            pairs: Vec::new(),
            modifiers: vec![KEYBOARD | 0x39],
        };
        assert!(!borrowed(&settings, true).1.caps_is_borrowed);
        assert!(borrowed(&settings, true).1.japanese_is_borrowed);
        // F20 is in use already.
        let used = Mapped {
            pairs: vec![pair(0x3A, 0x6F)],
            modifiers: Vec::new(),
        };
        assert!(!borrowed(&used, false).1.caps_is_borrowed);
    }
}
