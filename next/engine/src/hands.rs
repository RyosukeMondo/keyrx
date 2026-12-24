//! Which hand types a key.

use crate::Key;

/// The hand a key belongs to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Hand {
    Left,
    Right,
    /// Thumb keys, and keys whose place is not known: they go with both hands.
    Either,
}

/// Keys of the left hand, by where they are on ANSI, ISO and JIS keyboards.
/// Keys are places here, not letters, so this is right for Dvorak, too.
const LEFT: &[&str] = &[
    "Q", "W", "E", "R", "T", "A", "S", "D", "F", "G", "Z", "X", "C", "V", "B", "Num1", "Num2",
    "Num3", "Num4", "Num5", "F1", "F2", "F3", "F4", "F5", "Escape", "Tab", "CapsLock", "Grave",
    "Zenkaku", "LShift", "LCtrl", "Iso102nd",
];

const RIGHT: &[&str] = &[
    "Y",
    "U",
    "I",
    "O",
    "P",
    "H",
    "J",
    "K",
    "L",
    "N",
    "M",
    "Num6",
    "Num7",
    "Num8",
    "Num9",
    "Num0",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Minus",
    "Equal",
    "Yen",
    "Backspace",
    "LeftBracket",
    "RightBracket",
    "Backslash",
    "Semicolon",
    "Quote",
    "Enter",
    "Comma",
    "Period",
    "Slash",
    "Ro",
    "RShift",
    "RCtrl",
    "Insert",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Left",
    "Right",
    "Up",
    "Down",
    "PrintScreen",
    "ScrollLock",
    "Pause",
    "NumLock",
    "Numpad0",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
    "Numpad8",
    "Numpad9",
    "NumpadDivide",
    "NumpadMultiply",
    "NumpadSubtract",
    "NumpadAdd",
    "NumpadEnter",
    "NumpadDecimal",
];

impl Hand {
    /// The hand a touch typist uses for `key`. Space, Alt, Meta, the Japanese
    /// keys beside Space, and media keys go with [`Hand::Either`].
    #[must_use]
    pub fn usual(key: Key) -> Self {
        if let Some(hand) = key.masked_hand() {
            return hand;
        }
        let Some(name) = key.name() else {
            return Self::Either;
        };
        if LEFT.contains(&name) {
            Self::Left
        } else if RIGHT.contains(&name) {
            Self::Right
        } else {
            Self::Either
        }
    }

    /// Whether both keys are typed with the same hand for sure.
    #[must_use]
    pub fn same(self, other: Self) -> bool {
        self == other && self != Self::Either
    }
}

#[cfg(test)]
mod tests {
    use super::{Hand, LEFT, RIGHT};
    use crate::Key;

    #[test]
    fn every_name_is_a_key_and_in_one_list() {
        for name in LEFT.iter().chain(RIGHT) {
            assert!(Key::from_name(name).is_some(), "{name}");
        }
        assert!(LEFT.iter().all(|name| !RIGHT.contains(name)));
    }

    #[test]
    fn a_hidden_key_can_keep_its_hand() {
        for hand in [Hand::Left, Hand::Right, Hand::Either] {
            let hidden = Key::masked(7, hand);
            assert_eq!(hidden.masked_hand(), Some(hand));
            assert_eq!(Hand::usual(hidden), hand);
            assert_eq!(hidden.name(), None);
        }
        assert_eq!(Hand::usual(Key(0xE000)), Hand::Either);
    }
}
