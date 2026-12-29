//! Physical and output keys.

use crate::Hand;

/// One key, independent of the operating system.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Key(pub u16);

impl Key {
    /// Ids from here up never name a real key; masked recordings use them.
    pub const FIRST_MASKED: u16 = 0xF000;

    /// Bits of a masked id that tell the hand, and the bits for the number.
    const HAND: u16 = 0x0C00;
    const NUMBER: u16 = 0x03FF;

    /// A key that is only known by a number, and by its hand if that matters.
    #[must_use]
    pub const fn masked(number: u16, hand: Hand) -> Self {
        let hand = match hand {
            Hand::Either => 0,
            Hand::Left => 0x0400,
            Hand::Right => 0x0800,
        };
        Self(Self::FIRST_MASKED | hand | (number & Self::NUMBER))
    }

    /// The hand of a masked key.
    #[must_use]
    pub const fn masked_hand(self) -> Option<Hand> {
        if self.0 < Self::FIRST_MASKED {
            return None;
        }
        Some(match self.0 & Self::HAND {
            0x0400 => Hand::Left,
            0x0800 => Hand::Right,
            _ => Hand::Either,
        })
    }

    /// The number of a masked key.
    #[must_use]
    pub const fn masked_number(self) -> u16 {
        self.0 & Self::NUMBER
    }

    /// The key called `name` in configuration files.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        KEY_NAMES
            .iter()
            .find(|(_, n)| *n == name)
            .map(|&(id, _)| Self(id))
    }

    /// The name used in configuration files, if this is a real key.
    #[must_use]
    pub fn name(self) -> Option<&'static str> {
        let at = KEY_NAMES
            .binary_search_by_key(&self.0, |&(id, _)| id)
            .ok()?;
        KEY_NAMES.get(at).map(|&(_, name)| name)
    }

    /// Shift, Ctrl, Alt and Meta, left and right.
    #[must_use]
    pub const fn is_modifier(self) -> bool {
        matches!(self.0, 0x100..=0x107)
    }

    /// Which modifier it is, left or right.
    #[must_use]
    pub const fn modifier(self) -> Option<Modifier> {
        Some(match self.0 {
            0x100 | 0x101 => Modifier::Shift,
            0x102 | 0x103 => Modifier::Ctrl,
            0x104 | 0x105 => Modifier::Alt,
            0x106 | 0x107 => Modifier::Meta,
            _ => return None,
        })
    }
}

/// A modifier, whichever side it is on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Modifier {
    Shift,
    Ctrl,
    Alt,
    Meta,
}

impl Modifier {
    /// Every one, with its name in configuration files.
    pub const NAMES: [(Self, &'static str); 4] = [
        (Self::Shift, "Shift"),
        (Self::Ctrl, "Ctrl"),
        (Self::Alt, "Alt"),
        (Self::Meta, "Meta"),
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Shift => "Shift",
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Meta => "Meta",
        }
    }
}

/// Every key: id and name, sorted by id.
pub const KEY_NAMES: &[(u16, &str)] = &[
    (0x000, "A"),
    (0x001, "B"),
    (0x002, "C"),
    (0x003, "D"),
    (0x004, "E"),
    (0x005, "F"),
    (0x006, "G"),
    (0x007, "H"),
    (0x008, "I"),
    (0x009, "J"),
    (0x00A, "K"),
    (0x00B, "L"),
    (0x00C, "M"),
    (0x00D, "N"),
    (0x00E, "O"),
    (0x00F, "P"),
    (0x010, "Q"),
    (0x011, "R"),
    (0x012, "S"),
    (0x013, "T"),
    (0x014, "U"),
    (0x015, "V"),
    (0x016, "W"),
    (0x017, "X"),
    (0x018, "Y"),
    (0x019, "Z"),
    (0x020, "Num0"),
    (0x021, "Num1"),
    (0x022, "Num2"),
    (0x023, "Num3"),
    (0x024, "Num4"),
    (0x025, "Num5"),
    (0x026, "Num6"),
    (0x027, "Num7"),
    (0x028, "Num8"),
    (0x029, "Num9"),
    (0x030, "F1"),
    (0x031, "F2"),
    (0x032, "F3"),
    (0x033, "F4"),
    (0x034, "F5"),
    (0x035, "F6"),
    (0x036, "F7"),
    (0x037, "F8"),
    (0x038, "F9"),
    (0x039, "F10"),
    (0x03A, "F11"),
    (0x03B, "F12"),
    (0x100, "LShift"),
    (0x101, "RShift"),
    (0x102, "LCtrl"),
    (0x103, "RCtrl"),
    (0x104, "LAlt"),
    (0x105, "RAlt"),
    (0x106, "LMeta"),
    (0x107, "RMeta"),
    (0x200, "Escape"),
    (0x201, "Enter"),
    (0x202, "Backspace"),
    (0x203, "Tab"),
    (0x204, "Space"),
    (0x205, "CapsLock"),
    (0x206, "NumLock"),
    (0x207, "ScrollLock"),
    (0x208, "PrintScreen"),
    (0x209, "Pause"),
    (0x20A, "Insert"),
    (0x20B, "Delete"),
    (0x20C, "Home"),
    (0x20D, "End"),
    (0x20E, "PageUp"),
    (0x20F, "PageDown"),
    (0x210, "Left"),
    (0x211, "Right"),
    (0x212, "Up"),
    (0x213, "Down"),
    (0x220, "LeftBracket"),
    (0x221, "RightBracket"),
    (0x222, "Backslash"),
    (0x223, "Semicolon"),
    (0x224, "Quote"),
    (0x225, "Comma"),
    (0x226, "Period"),
    (0x227, "Slash"),
    (0x228, "Grave"),
    (0x229, "Minus"),
    (0x22A, "Equal"),
    (0x230, "Numpad0"),
    (0x231, "Numpad1"),
    (0x232, "Numpad2"),
    (0x233, "Numpad3"),
    (0x234, "Numpad4"),
    (0x235, "Numpad5"),
    (0x236, "Numpad6"),
    (0x237, "Numpad7"),
    (0x238, "Numpad8"),
    (0x239, "Numpad9"),
    (0x23A, "NumpadDivide"),
    (0x23B, "NumpadMultiply"),
    (0x23C, "NumpadSubtract"),
    (0x23D, "NumpadAdd"),
    (0x23E, "NumpadEnter"),
    (0x23F, "NumpadDecimal"),
    (0x240, "F13"),
    (0x241, "F14"),
    (0x242, "F15"),
    (0x243, "F16"),
    (0x244, "F17"),
    (0x245, "F18"),
    (0x246, "F19"),
    (0x247, "F20"),
    (0x248, "F21"),
    (0x249, "F22"),
    (0x24A, "F23"),
    (0x24B, "F24"),
    (0x250, "Mute"),
    (0x251, "VolumeDown"),
    (0x252, "VolumeUp"),
    (0x253, "MediaPlayPause"),
    (0x254, "MediaStop"),
    (0x255, "MediaPrevious"),
    (0x256, "MediaNext"),
    (0x260, "Power"),
    (0x261, "Sleep"),
    (0x262, "Wake"),
    (0x270, "BrowserBack"),
    (0x271, "BrowserForward"),
    (0x272, "BrowserRefresh"),
    (0x273, "BrowserStop"),
    (0x274, "BrowserSearch"),
    (0x275, "BrowserFavorites"),
    (0x276, "BrowserHome"),
    (0x280, "AppMail"),
    (0x281, "AppCalculator"),
    (0x282, "AppMyComputer"),
    (0x290, "Menu"),
    (0x291, "Help"),
    (0x292, "Select"),
    (0x293, "Execute"),
    (0x294, "Undo"),
    (0x295, "Redo"),
    (0x296, "Cut"),
    (0x297, "Copy"),
    (0x298, "Paste"),
    (0x299, "Find"),
    (0x300, "Zenkaku"),
    (0x301, "Katakana"),
    (0x302, "Hiragana"),
    (0x303, "Henkan"),
    (0x304, "Muhenkan"),
    (0x305, "Yen"),
    (0x306, "Ro"),
    (0x307, "KatakanaHiragana"),
    (0x310, "Hangeul"),
    (0x311, "Hanja"),
    (0x320, "Iso102nd"),
];
