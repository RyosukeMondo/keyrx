//! The one table between keys as macOS says them and keyrx keys.
//!
//! A [`Place`] is a key by its virtual key code (`kVK_*` of `HIToolbox/Events.h`),
//! which names a position, whatever the layout. Media keys have no such code;
//! they are known by their `NX_KEYTYPE_*` number of `ev_keymap.h`.
//!
//! macOS gives some keys no code at all, and some two keys the same one. How
//! keyrx tells them apart all the same: [`crate::borrow`].

use keyrx_engine::Key;

/// A key of a keyboard, or one to send.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Place(pub u16);

/// Added to an `NX_KEYTYPE_*` number.
pub const MEDIA: u16 = 0x100;
/// Keys that share a code with another one, or have none. The numbers are ours.
const OURS: u16 = 0x200;

pub const CAPS_LOCK: Place = Place(0x39);
pub const FN: Place = Place(0x3F);
pub const HENKAN: Place = Place(OURS);
pub const MUHENKAN: Place = Place(OURS + 1);
pub const KATAKANA_HIRAGANA: Place = Place(OURS + 2);
const PRINT_SCREEN: Place = Place(OURS + 3);
const SCROLL_LOCK: Place = Place(OURS + 4);
const PAUSE: Place = Place(OURS + 5);

/// Place, key; sorted by place. Each place and each key is here once.
#[rustfmt::skip]
const TABLE: &[(u16, Key)] = &[
    (0x00, Key(0x000)), // A
    (0x01, Key(0x012)), // S
    (0x02, Key(0x003)), // D
    (0x03, Key(0x005)), // F
    (0x04, Key(0x007)), // H
    (0x05, Key(0x006)), // G
    (0x06, Key(0x019)), // Z
    (0x07, Key(0x017)), // X
    (0x08, Key(0x002)), // C
    (0x09, Key(0x015)), // V
    (0x0A, Key(0x320)), // Iso102nd
    (0x0B, Key(0x001)), // B
    (0x0C, Key(0x010)), // Q
    (0x0D, Key(0x016)), // W
    (0x0E, Key(0x004)), // E
    (0x0F, Key(0x011)), // R
    (0x10, Key(0x018)), // Y
    (0x11, Key(0x013)), // T
    (0x12, Key(0x021)), // Num1
    (0x13, Key(0x022)), // Num2
    (0x14, Key(0x023)), // Num3
    (0x15, Key(0x024)), // Num4
    (0x16, Key(0x026)), // Num6
    (0x17, Key(0x025)), // Num5
    (0x18, Key(0x22A)), // Equal
    (0x19, Key(0x029)), // Num9
    (0x1A, Key(0x027)), // Num7
    (0x1B, Key(0x229)), // Minus
    (0x1C, Key(0x028)), // Num8
    (0x1D, Key(0x020)), // Num0
    (0x1E, Key(0x221)), // RightBracket
    (0x1F, Key(0x00E)), // O
    (0x20, Key(0x014)), // U
    (0x21, Key(0x220)), // LeftBracket
    (0x22, Key(0x008)), // I
    (0x23, Key(0x00F)), // P
    (0x24, Key(0x201)), // Enter
    (0x25, Key(0x00B)), // L
    (0x26, Key(0x009)), // J
    (0x27, Key(0x224)), // Quote
    (0x28, Key(0x00A)), // K
    (0x29, Key(0x223)), // Semicolon
    (0x2A, Key(0x222)), // Backslash
    (0x2B, Key(0x225)), // Comma
    (0x2C, Key(0x227)), // Slash
    (0x2D, Key(0x00D)), // N
    (0x2E, Key(0x00C)), // M
    (0x2F, Key(0x226)), // Period
    (0x30, Key(0x203)), // Tab
    (0x31, Key(0x204)), // Space
    (0x32, Key(0x228)), // Grave, and Zenkaku of a Japanese PC keyboard
    (0x33, Key(0x202)), // Backspace
    (0x35, Key(0x200)), // Escape
    (0x36, Key(0x107)), // RMeta, right Command
    (0x37, Key(0x106)), // LMeta, left Command
    (0x38, Key(0x100)), // LShift
    (0x39, Key(0x205)), // CapsLock
    (0x3A, Key(0x104)), // LAlt, left Option
    (0x3B, Key(0x102)), // LCtrl
    (0x3C, Key(0x101)), // RShift
    (0x3D, Key(0x105)), // RAlt, right Option
    (0x3E, Key(0x103)), // RCtrl
    (0x40, Key(0x244)), // F17
    (0x41, Key(0x23F)), // NumpadDecimal
    (0x43, Key(0x23B)), // NumpadMultiply
    (0x45, Key(0x23D)), // NumpadAdd
    (0x47, Key(0x206)), // NumLock, "clear" on an Apple keyboard
    (0x4B, Key(0x23A)), // NumpadDivide
    (0x4C, Key(0x23E)), // NumpadEnter
    (0x4E, Key(0x23C)), // NumpadSubtract
    (0x4F, Key(0x245)), // F18
    (0x50, Key(0x246)), // F19
    (0x52, Key(0x230)), // Numpad0
    (0x53, Key(0x231)), // Numpad1
    (0x54, Key(0x232)), // Numpad2
    (0x55, Key(0x233)), // Numpad3
    (0x56, Key(0x234)), // Numpad4
    (0x57, Key(0x235)), // Numpad5
    (0x58, Key(0x236)), // Numpad6
    (0x59, Key(0x237)), // Numpad7
    (0x5A, Key(0x247)), // F20
    (0x5B, Key(0x238)), // Numpad8
    (0x5C, Key(0x239)), // Numpad9
    (0x5D, Key(0x305)), // Yen
    (0x5E, Key(0x306)), // Ro
    (0x60, Key(0x034)), // F5
    (0x61, Key(0x035)), // F6
    (0x62, Key(0x036)), // F7
    (0x63, Key(0x032)), // F3
    (0x64, Key(0x037)), // F8
    (0x65, Key(0x038)), // F9
    (0x66, Key(0x311)), // Hanja: 英数 of an Apple keyboard, the same key as on Linux and Windows
    (0x67, Key(0x03A)), // F11
    (0x68, Key(0x310)), // Hangeul: かな of an Apple keyboard, as above
    (0x69, Key(0x240)), // F13
    (0x6A, Key(0x243)), // F16
    (0x6B, Key(0x241)), // F14
    (0x6D, Key(0x039)), // F10
    (0x6E, Key(0x290)), // Menu
    (0x6F, Key(0x03B)), // F12
    (0x71, Key(0x242)), // F15
    (0x72, Key(0x20A)), // Insert, "help" on an old Apple keyboard
    (0x73, Key(0x20C)), // Home
    (0x74, Key(0x20E)), // PageUp
    (0x75, Key(0x20B)), // Delete
    (0x76, Key(0x033)), // F4
    (0x77, Key(0x20D)), // End
    (0x78, Key(0x031)), // F2
    (0x79, Key(0x20F)), // PageDown
    (0x7A, Key(0x030)), // F1
    (0x7B, Key(0x210)), // Left
    (0x7C, Key(0x211)), // Right
    (0x7D, Key(0x213)), // Down
    (0x7E, Key(0x212)), // Up
    (0x100, Key(0x252)), // VolumeUp
    (0x101, Key(0x251)), // VolumeDown
    (0x107, Key(0x250)), // Mute
    (0x110, Key(0x253)), // MediaPlayPause
    (0x111, Key(0x256)), // MediaNext
    (0x112, Key(0x255)), // MediaPrevious
    (0x200, Key(0x303)), // Henkan
    (0x201, Key(0x304)), // Muhenkan
    (0x202, Key(0x307)), // KatakanaHiragana
    (0x203, Key(0x208)), // PrintScreen
    (0x204, Key(0x207)), // ScrollLock
    (0x205, Key(0x209)), // Pause
];

/// Zenkaku has the place of Grave on every keyboard.
const ZENKAKU: Key = Key(0x300);
const GRAVE: Key = Key(0x228);

/// The bits of an event that say which modifiers are down: first the one for
/// both sides, which programs look at, then the one for this side
/// (`IOLLEvent.h`).
const MODIFIERS: &[(Place, u64)] = &[
    (Place(0x38), 0x2_0000 | 0x0002),
    (Place(0x3C), 0x2_0000 | 0x0004),
    (Place(0x3B), 0x4_0000 | 0x0001),
    (Place(0x3E), 0x4_0000 | 0x2000),
    (Place(0x3A), 0x8_0000 | 0x0020),
    (Place(0x3D), 0x8_0000 | 0x0040),
    (Place(0x37), 0x10_0000 | 0x0008),
    (Place(0x36), 0x10_0000 | 0x0010),
];
const SIDES: u64 = 0xFFFF;
/// Every bit in [`MODIFIERS`].
pub const ALL_MODIFIERS: u64 = 0x1E_207F;
pub const CAPS_LOCK_IS_ON: u64 = 0x1_0000;
const NUMBER_PAD: u64 = 0x20_0000;
const HELP: u64 = 0x40_0000;
pub const FN_IS_DOWN: u64 = 0x80_0000;

/// What a keyboard's codes mean, as far as that differs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Meaning {
    /// `CapsLock` comes as F20.
    pub caps_is_borrowed: bool,
    /// No keyboard of Apple: F13 to F15 are `PrintScreen`, `ScrollLock` and
    /// Pause.
    pub pc: bool,
    /// And F17 to F19 are the keys that macOS has no code for.
    pub japanese_is_borrowed: bool,
}

impl Place {
    /// The key of a keyboard that says `code`.
    #[must_use]
    pub const fn of_code(code: u16, meaning: Meaning) -> Self {
        let Meaning {
            caps_is_borrowed,
            pc,
            japanese_is_borrowed,
        } = meaning;
        match code {
            0x5A if caps_is_borrowed => CAPS_LOCK,
            0x50 if pc && japanese_is_borrowed => HENKAN,
            0x4F if pc && japanese_is_borrowed => MUHENKAN,
            0x40 if pc && japanese_is_borrowed => KATAKANA_HIRAGANA,
            0x69 if pc => PRINT_SCREEN,
            0x6B if pc => SCROLL_LOCK,
            0x71 if pc => PAUSE,
            code => Self(code),
        }
    }

    /// The code to send; `None`: macOS has none for this key.
    #[must_use]
    pub const fn code(self) -> Option<u16> {
        match self {
            HENKAN | MUHENKAN | KATAKANA_HIRAGANA => None,
            PRINT_SCREEN => Some(0x69),
            SCROLL_LOCK => Some(0x6B),
            PAUSE => Some(0x71),
            Self(code) => Some(code),
        }
    }

    /// The key at this place, if it has a name.
    #[must_use]
    pub fn key(self) -> Option<Key> {
        let at = TABLE.binary_search_by_key(&self.0, |row| row.0).ok()?;
        TABLE.get(at).map(|row| row.1)
    }

    /// Where a key is; `None` if macOS has nothing like it.
    #[must_use]
    pub fn of_key(key: Key) -> Option<Self> {
        let key = if key == ZENKAKU { GRAVE } else { key };
        let row = TABLE.iter().find(|row| row.1 == key);
        row.map(|row| Self(row.0))
    }

    #[must_use]
    pub const fn is_media(self) -> bool {
        self.0 & 0xFF00 == MEDIA
    }

    /// The bits that this key sets while it is down.
    #[must_use]
    pub fn modifier(self) -> Option<u64> {
        let mut all = MODIFIERS.iter();
        all.find(|(place, _)| *place == self).map(|(_, bits)| *bits)
    }

    /// Whether `flags` of an event say that this modifier is down.
    #[must_use]
    pub fn is_down_in(self, flags: u64) -> bool {
        self.modifier().is_some_and(|m| flags & m & SIDES != 0)
    }

    /// The bits that an event of this key always has.
    #[must_use]
    pub const fn own_flags(self) -> u64 {
        let Some(code) = self.code() else {
            return 0;
        };
        match code {
            0x7B..=0x7E => FN_IS_DOWN | NUMBER_PAD,
            0x72 => FN_IS_DOWN | HELP,
            0x41 | 0x43 | 0x45 | 0x4B | 0x4C | 0x4E | 0x51..=0x59 | 0x5B | 0x5C => NUMBER_PAD,
            0x40
            | 0x47
            | 0x4F
            | 0x50
            | 0x60..=0x65
            | 0x67
            | 0x69..=0x6B
            | 0x6D
            | 0x6F
            | 0x71
            | 0x73..=0x7A => FN_IS_DOWN,
            _ => 0,
        }
    }

    /// Whether macOS says it by its flags only, not as a key.
    #[must_use]
    pub fn is_flag(self) -> bool {
        self.modifier().is_some() || matches!(self, CAPS_LOCK | FN)
    }

    /// Whether a keyboard repeats it while it is held.
    #[must_use]
    pub fn repeats(self) -> bool {
        !self.is_flag()
    }

    /// Places have numbers below [`Place::NUMBERS`], for a table of bits.
    #[must_use]
    pub const fn number(self) -> usize {
        self.0 as usize
    }

    pub const NUMBERS: usize = 0x300;

    /// Every key that keyrx knows here.
    pub fn all() -> impl Iterator<Item = Self> {
        TABLE.iter().map(|row| Self(row.0))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use keyrx_engine::KEY_NAMES;

    #[test]
    fn each_place_and_each_key_is_there_once() {
        assert!(TABLE.windows(2).all(|two| two[0].0 < two[1].0));
        for (place, key) in TABLE {
            assert!(key.name().is_some(), "{key:?}");
            assert_eq!(Place(*place).key(), Some(*key));
            assert_eq!(Place::of_key(*key), Some(Place(*place)));
            assert!(Place(*place).number() < Place::NUMBERS);
        }
    }

    /// Whoever adds a key to keyrx has to decide about macOS, too.
    #[test]
    fn the_keys_that_macos_does_not_have_are_known() {
        let none = |(id, _): &&(u16, &str)| Place::of_key(Key(*id)).is_none();
        let missing: Vec<_> = KEY_NAMES.iter().filter(none).map(|(_, n)| *n).collect();
        let expected = "F21 F22 F23 F24 MediaStop Power Sleep Wake BrowserBack BrowserForward \
                        BrowserRefresh BrowserStop BrowserSearch BrowserFavorites BrowserHome \
                        AppMail AppCalculator AppMyComputer Help Select Execute Undo Redo Cut \
                        Copy Paste Find Katakana Hiragana";
        assert_eq!(missing.join(" "), expected);
    }

    /// Some by hand from `HIToolbox/Events.h`, against a shifted table.
    #[test]
    fn known_codes() {
        for (code, name) in [
            (0x00, "A"),
            (0x0C, "Q"),
            (0x24, "Enter"),
            (0x31, "Space"),
            (0x35, "Escape"),
            (0x5D, "Yen"),
            (0x5E, "Ro"),
            (0x7A, "F1"),
            (0x7E, "Up"),
        ] {
            assert_eq!(Place(code).key(), Key::from_name(name), "{name}");
        }
    }

    #[test]
    fn all_modifiers_are_all() {
        let all = MODIFIERS.iter().fold(0, |all, (_, bits)| all | bits);
        assert_eq!(all, ALL_MODIFIERS);
    }

    #[test]
    fn a_modifier_knows_its_side() {
        let (left, right) = (Place(0x38), Place(0x3C));
        let both = left.modifier().unwrap() | right.modifier().unwrap();
        assert!(left.is_down_in(both) && right.is_down_in(both));
        let one = right.modifier().unwrap();
        assert!(!left.is_down_in(one) && right.is_down_in(one));
        assert!(!Place(0).is_down_in(u64::MAX));
    }
}
