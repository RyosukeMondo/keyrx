//! The one table between keys as Windows says them and keyrx keys.
//!
//! A [`Place`] is a key by its scan code (set 1), with `0xE000` added if it is
//! "extended". Media keys of USB keyboards come without a scan code; they are
//! known by their virtual key. Scan codes: "Keyboard Scan Code Specification"
//! and "USB HID to PS/2 Scan Code Translation Table" of Microsoft.

use keyrx_engine::Key;

use crate::front::OURS_ON_THE_PAD;

/// A key of a keyboard, or one to send.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Place(pub u16);

const EXTENDED: u16 = 0xE000;
/// Together with a virtual key: there is no scan code.
const VIRTUAL: u16 = 0xF000;

const PAUSE: u16 = 0x45;
const NUM_LOCK: u16 = 0xE045;
const PRINT_SCREEN: u16 = 0xE037;
const VK_NUMLOCK: u32 = 0x90;
const VK_PAUSE: u32 = 0x13;

/// Place, virtual key, key; sorted by place. With a virtual key it is sent by
/// that one, because the scan code alone does not mean it, or not on every
/// layout.
#[rustfmt::skip]
const TABLE: &[(u16, u8, Key)] = &[
    (0x0001, 0x00, Key(0x200)), // Escape
    (0x0002, 0x00, Key(0x021)), // Num1
    (0x0003, 0x00, Key(0x022)), // Num2
    (0x0004, 0x00, Key(0x023)), // Num3
    (0x0005, 0x00, Key(0x024)), // Num4
    (0x0006, 0x00, Key(0x025)), // Num5
    (0x0007, 0x00, Key(0x026)), // Num6
    (0x0008, 0x00, Key(0x027)), // Num7
    (0x0009, 0x00, Key(0x028)), // Num8
    (0x000A, 0x00, Key(0x029)), // Num9
    (0x000B, 0x00, Key(0x020)), // Num0
    (0x000C, 0x00, Key(0x229)), // Minus
    (0x000D, 0x00, Key(0x22A)), // Equal
    (0x000E, 0x00, Key(0x202)), // Backspace
    (0x000F, 0x00, Key(0x203)), // Tab
    (0x0010, 0x00, Key(0x010)), // Q
    (0x0011, 0x00, Key(0x016)), // W
    (0x0012, 0x00, Key(0x004)), // E
    (0x0013, 0x00, Key(0x011)), // R
    (0x0014, 0x00, Key(0x013)), // T
    (0x0015, 0x00, Key(0x018)), // Y
    (0x0016, 0x00, Key(0x014)), // U
    (0x0017, 0x00, Key(0x008)), // I
    (0x0018, 0x00, Key(0x00E)), // O
    (0x0019, 0x00, Key(0x00F)), // P
    (0x001A, 0x00, Key(0x220)), // LeftBracket
    (0x001B, 0x00, Key(0x221)), // RightBracket
    (0x001C, 0x00, Key(0x201)), // Enter
    (0x001D, 0x00, Key(0x102)), // LCtrl
    (0x001E, 0x00, Key(0x000)), // A
    (0x001F, 0x00, Key(0x012)), // S
    (0x0020, 0x00, Key(0x003)), // D
    (0x0021, 0x00, Key(0x005)), // F
    (0x0022, 0x00, Key(0x006)), // G
    (0x0023, 0x00, Key(0x007)), // H
    (0x0024, 0x00, Key(0x009)), // J
    (0x0025, 0x00, Key(0x00A)), // K
    (0x0026, 0x00, Key(0x00B)), // L
    (0x0027, 0x00, Key(0x223)), // Semicolon
    (0x0028, 0x00, Key(0x224)), // Quote
    (0x0029, 0x00, Key(0x228)), // Grave
    (0x002A, 0x00, Key(0x100)), // LShift
    (0x002B, 0x00, Key(0x222)), // Backslash
    (0x002C, 0x00, Key(0x019)), // Z
    (0x002D, 0x00, Key(0x017)), // X
    (0x002E, 0x00, Key(0x002)), // C
    (0x002F, 0x00, Key(0x015)), // V
    (0x0030, 0x00, Key(0x001)), // B
    (0x0031, 0x00, Key(0x00D)), // N
    (0x0032, 0x00, Key(0x00C)), // M
    (0x0033, 0x00, Key(0x225)), // Comma
    (0x0034, 0x00, Key(0x226)), // Period
    (0x0035, 0x00, Key(0x227)), // Slash
    (0x0036, 0x00, Key(0x101)), // RShift
    (0x0037, 0x00, Key(0x23B)), // NumpadMultiply
    (0x0038, 0x00, Key(0x104)), // LAlt
    (0x0039, 0x00, Key(0x204)), // Space
    (0x003A, 0x00, Key(0x205)), // CapsLock
    (0x003B, 0x00, Key(0x030)), // F1
    (0x003C, 0x00, Key(0x031)), // F2
    (0x003D, 0x00, Key(0x032)), // F3
    (0x003E, 0x00, Key(0x033)), // F4
    (0x003F, 0x00, Key(0x034)), // F5
    (0x0040, 0x00, Key(0x035)), // F6
    (0x0041, 0x00, Key(0x036)), // F7
    (0x0042, 0x00, Key(0x037)), // F8
    (0x0043, 0x00, Key(0x038)), // F9
    (0x0044, 0x00, Key(0x039)), // F10
    (0x0045, 0x13, Key(0x209)), // Pause
    (0x0046, 0x00, Key(0x207)), // ScrollLock
    (0x0047, 0x00, Key(0x237)), // Numpad7
    (0x0048, 0x00, Key(0x238)), // Numpad8
    (0x0049, 0x00, Key(0x239)), // Numpad9
    (0x004A, 0x00, Key(0x23C)), // NumpadSubtract
    (0x004B, 0x00, Key(0x234)), // Numpad4
    (0x004C, 0x00, Key(0x235)), // Numpad5
    (0x004D, 0x00, Key(0x236)), // Numpad6
    (0x004E, 0x00, Key(0x23D)), // NumpadAdd
    (0x004F, 0x00, Key(0x231)), // Numpad1
    (0x0050, 0x00, Key(0x232)), // Numpad2
    (0x0051, 0x00, Key(0x233)), // Numpad3
    (0x0052, 0x00, Key(0x230)), // Numpad0
    (0x0053, 0x00, Key(0x23F)), // NumpadDecimal
    (0x0056, 0x00, Key(0x320)), // Iso102nd
    (0x0057, 0x00, Key(0x03A)), // F11
    (0x0058, 0x00, Key(0x03B)), // F12
    (0x0064, 0x00, Key(0x240)), // F13
    (0x0065, 0x00, Key(0x241)), // F14
    (0x0066, 0x00, Key(0x242)), // F15
    (0x0067, 0x00, Key(0x243)), // F16
    (0x0068, 0x00, Key(0x244)), // F17
    (0x0069, 0x00, Key(0x245)), // F18
    (0x006A, 0x00, Key(0x246)), // F19
    (0x006B, 0x00, Key(0x247)), // F20
    (0x006C, 0x00, Key(0x248)), // F21
    (0x006D, 0x00, Key(0x249)), // F22
    (0x006E, 0x00, Key(0x24A)), // F23
    (0x0070, 0x00, Key(0x307)), // KatakanaHiragana
    (0x0071, 0x00, Key(0x311)), // Hanja
    (0x0072, 0x00, Key(0x310)), // Hangeul
    (0x0073, 0x00, Key(0x306)), // Ro
    (0x0076, 0x00, Key(0x24B)), // F24
    (0x0077, 0x00, Key(0x302)), // Hiragana
    (0x0078, 0x00, Key(0x301)), // Katakana
    (0x0079, 0x00, Key(0x303)), // Henkan
    (0x007B, 0x00, Key(0x304)), // Muhenkan
    (0x007D, 0x00, Key(0x305)), // Yen
    (0xE010, 0xB1, Key(0x255)), // MediaPrevious
    (0xE019, 0xB0, Key(0x256)), // MediaNext
    (0xE01C, 0x00, Key(0x23E)), // NumpadEnter
    (0xE01D, 0x00, Key(0x103)), // RCtrl
    (0xE020, 0xAD, Key(0x250)), // Mute
    (0xE021, 0xB7, Key(0x281)), // AppCalculator
    (0xE022, 0xB3, Key(0x253)), // MediaPlayPause
    (0xE024, 0xB2, Key(0x254)), // MediaStop
    (0xE02E, 0xAE, Key(0x251)), // VolumeDown
    (0xE030, 0xAF, Key(0x252)), // VolumeUp
    (0xE032, 0xAC, Key(0x276)), // BrowserHome
    (0xE035, 0x00, Key(0x23A)), // NumpadDivide
    (0xE037, 0x2C, Key(0x208)), // PrintScreen
    (0xE038, 0x00, Key(0x105)), // RAlt
    (0xE045, 0x90, Key(0x206)), // NumLock
    (0xE046, 0x03, Key(0x209)), // Pause, while Ctrl is down
    (0xE047, 0x00, Key(0x20C)), // Home
    (0xE048, 0x00, Key(0x212)), // Up
    (0xE049, 0x00, Key(0x20E)), // PageUp
    (0xE04B, 0x00, Key(0x210)), // Left
    (0xE04D, 0x00, Key(0x211)), // Right
    (0xE04F, 0x00, Key(0x20D)), // End
    (0xE050, 0x00, Key(0x213)), // Down
    (0xE051, 0x00, Key(0x20F)), // PageDown
    (0xE052, 0x00, Key(0x20A)), // Insert
    (0xE053, 0x00, Key(0x20B)), // Delete
    (0xE05B, 0x00, Key(0x106)), // LMeta
    (0xE05C, 0x00, Key(0x107)), // RMeta
    (0xE05D, 0x00, Key(0x290)), // Menu
    (0xE05E, 0x00, Key(0x260)), // Power
    (0xE05F, 0x5F, Key(0x261)), // Sleep
    (0xE063, 0x00, Key(0x262)), // Wake
    (0xE065, 0xAA, Key(0x274)), // BrowserSearch
    (0xE066, 0xAB, Key(0x275)), // BrowserFavorites
    (0xE067, 0xA8, Key(0x272)), // BrowserRefresh
    (0xE068, 0xA9, Key(0x273)), // BrowserStop
    (0xE069, 0xA7, Key(0x271)), // BrowserForward
    (0xE06A, 0xA6, Key(0x270)), // BrowserBack
    (0xE06B, 0xB6, Key(0x282)), // AppMyComputer
    (0xE06C, 0xB4, Key(0x280)), // AppMail
    (0xF029, 0x29, Key(0x292)), // Select
    (0xF02B, 0x2B, Key(0x293)), // Execute
    (0xF02F, 0x2F, Key(0x291)), // Help
];

pub const CAPS_LOCK: Place = Place(0x3A);
pub const VK_CAPITAL: u32 = 0x14;

/// Keys of a Japanese layout that Windows believes to be down until the next
/// one of them comes, because it never hears of their release.
#[must_use]
pub fn never_ends(vk: u32) -> bool {
    (0xF0..=0xFD).contains(&vk)
}

/// Together with Ctrl this key means "Break", and programs know that by another
/// code.
pub const PAUSE_KEY: Place = Place(PAUSE);
pub const BREAK: Place = Place(0xE046);

/// Names that mean nothing on Windows: it has no such keys.
pub const NOT_ON_WINDOWS: [&str; 6] = ["Undo", "Redo", "Cut", "Copy", "Paste", "Find"];

/// A key event as the hook gets it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Raw {
    pub scan: u32,
    pub vk: u32,
    pub extended: bool,
    pub down: bool,
    /// Sent by a program.
    pub injected: bool,
    /// `dwExtraInfo`.
    pub extra: usize,
    /// The hook is asked so late that Windows did not wait: the programs have it.
    pub late: bool,
    /// When Windows got it from the keyboard, in its milliseconds.
    pub time: u32,
}

impl Raw {
    /// A key as Raw Input tells it (`RAWKEYBOARD`). `None`: no key moved, the
    /// keyboard only said more about the one before or after.
    #[must_use]
    pub fn told(make: u16, flags: u16, vk: u16, extra: u32, time: u32) -> Option<Self> {
        const UP: u16 = 1;
        const E0: u16 = 2;
        const E1: u16 = 4;
        const NO_KEY: u16 = 0xFF;
        // Pause says "E1 1D" and then "45"; a hook gets only the second one.
        let is_pause = flags & E1 != 0;
        if vk == NO_KEY && !is_pause {
            return None;
        }
        let raw = Self {
            scan: if is_pause {
                u32::from(PAUSE)
            } else {
                u32::from(make)
            },
            vk: if is_pause { VK_PAUSE } else { u32::from(vk) },
            extended: flags & E0 != 0,
            down: flags & UP == 0,
            extra: extra as usize,
            time,
            ..Self::default()
        };
        (!raw.is_made_up()).then_some(raw)
    }

    /// Windows makes some events itself: the left Ctrl before `AltGr`, and
    /// Shift around keys of the number pad. No key moved.
    #[must_use]
    pub fn is_made_up(&self) -> bool {
        const MADE_UP: u32 = 0x200;
        self.scan & MADE_UP != 0 || self.extended && self.scan == 0x2A
    }

    /// The left Shift is 0, the right one 1.
    #[must_use]
    pub fn shift_side(&self) -> Option<usize> {
        match self.scan & 0xFF {
            0x2A => Some(0),
            0x36 => Some(1),
            _ => None,
        }
    }

    /// The key it is about.
    #[must_use]
    pub fn place(&self) -> Place {
        let scan = u16::try_from(self.scan & 0xFF).unwrap_or(0);
        Place(match (scan, self.extended) {
            (0, _) => return Place::of_vk(self.vk),
            // Windows marks these two the other way round than their keyboards.
            (0x45, extended) if extended || self.vk == VK_NUMLOCK => NUM_LOCK,
            // Ctrl+Pause.
            (0x46, true) => PAUSE,
            // Alt+PrintScreen.
            (0x54, false) => PRINT_SCREEN,
            // The right Shift is "extended" for a hook. The others were moved
            // here by a "Scancode Map" of yamy, so that a hook gets their
            // release (`docs/rebuild/28-yamy.md`).
            (0x36 | 0x29 | 0x3A | 0x70 | 0x7B, true) => scan,
            (_, true) => EXTENDED | scan,
            (_, false) => scan,
        })
    }

    /// Whether a hand moved it, or Windows itself: a Shift that comes back after a
    /// key of the number pad says that a program sent it if one sent that key.
    #[must_use]
    pub fn is_no_program(&self) -> bool {
        !self.injected || self.extra == OURS_ON_THE_PAD && self.shift_side().is_some()
    }

    /// On a Japanese layout Windows tells a hook that these keys were pressed,
    /// but not that they were released (seen in Windows 11, 2026-12-25).
    #[must_use]
    pub fn has_no_release(&self) -> bool {
        let japanese = matches!(self.scan, 0x29 | 0x3A | 0x70 | 0x7B);
        japanese && !self.extended && (self.vk == 0x19 || never_ends(self.vk))
    }

    /// The press of a `CapsLock` whose release Windows would keep for itself.
    /// The layout decides that at the press, and with Shift there is one: see
    /// [`crate::front::Front::see`].
    #[must_use]
    pub fn hides_its_release(&self) -> bool {
        self.down && self.scan == u32::from(CAPS_LOCK.0) && self.has_no_release()
    }
}

/// How `SendInput` is told about a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Send {
    /// 0: by scan code.
    pub vk: u16,
    pub scan: u16,
    pub extended: bool,
}

fn row(place: u16) -> Option<&'static (u16, u8, Key)> {
    let at = TABLE.binary_search_by_key(&place, |row| row.0).ok()?;
    TABLE.get(at)
}

impl Place {
    fn of_vk(vk: u32) -> Self {
        let vk = u8::try_from(vk).unwrap_or(0);
        let row = TABLE.iter().find(|row| vk != 0 && row.1 == vk);
        Self(row.map_or(VIRTUAL | u16::from(vk), |row| row.0))
    }

    /// The key at this place, if it has a name.
    #[must_use]
    pub fn key(self) -> Option<Key> {
        row(self.0).map(|row| row.2)
    }

    /// Where a key is; `None` if Windows has no such key.
    #[must_use]
    pub fn of_key(key: Key) -> Option<Self> {
        /// Japanese keyboards send the code of `Grave` for this key. `0x76`,
        /// which the table of Microsoft gives, means F24 to Windows.
        const ZENKAKU: Key = Key(0x300);
        let key = if key == ZENKAKU { Key(0x228) } else { key };
        let row = TABLE.iter().find(|row| row.2 == key);
        row.map(|row| Self(row.0))
    }

    #[must_use]
    pub fn send(self) -> Send {
        let low = self.0 & 0xFF;
        if self.0 & VIRTUAL == VIRTUAL {
            let (vk, scan, extended) = (low, 0, false);
            return Send { vk, scan, extended };
        }
        Send {
            vk: row(self.0).map_or(0, |row| u16::from(row.1)),
            scan: low,
            extended: self.0 & EXTENDED == EXTENDED,
        }
    }

    /// Whether it is on the number pad and changes with `NumLock`.
    #[must_use]
    pub fn is_on_the_pad(self) -> bool {
        matches!(self.0, 0x47..=0x49 | 0x4B..=0x4D | 0x4F..=0x53)
    }

    /// Places have numbers below [`Place::NUMBERS`], for a table of bits.
    #[must_use]
    pub fn number(self) -> usize {
        let part = match self.0 & VIRTUAL {
            VIRTUAL => 2,
            EXTENDED => 1,
            _ => 0,
        };
        part * 256 + usize::from(self.0 & 0xFF)
    }

    pub const NUMBERS: usize = 3 * 256;

    #[must_use]
    pub fn of_number(number: usize) -> Self {
        let low = u16::try_from(number % 256).unwrap_or(0);
        Self(match number / 256 {
            0 => low,
            1 => EXTENDED | low,
            _ => VIRTUAL | low,
        })
    }
}

#[cfg(test)]
mod tests;
