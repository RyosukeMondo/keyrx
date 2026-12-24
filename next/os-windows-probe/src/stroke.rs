//! One key going down or up, without ever saying which key.

use std::fmt;

/// Number of a keyboard in this run, in order of appearance. Says nothing
/// about the maker or the serial number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Device(pub u16);

/// Kept in memory to match the two views of a stroke; never printed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key(u16);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stroke {
    key: Key,
    pub down: bool,
}

impl fmt::Debug for Stroke {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.down { "press" } else { "release" })
    }
}

/// Set in the scan code of the left Ctrl that Windows adds before AltGr. Raw
/// Input never shows it.
const MADE_UP: u32 = 0x200;
const RIGHT_SHIFT: u16 = 0x36;
const NUM_LOCK_OR_PAUSE: u16 = 0x45;
const LEFT_SHIFT: u16 = 0x2a;
const LEFT_CTRL: u16 = 0x1d;
const ESCAPE: u16 = 0x01;
const PRINT_SCREEN: u16 = 0x37;
const PRINT_SCREEN_WITH_ALT: u16 = 0x54;
const EXTENDED: u16 = 0x100;
const OVERRUN: u16 = 0xff;

impl Stroke {
    /// From the hook. `None` for a key no keyboard sent.
    #[must_use]
    pub fn from_hook(scan: u32, extended: bool, down: bool) -> Option<Self> {
        if scan & MADE_UP != 0 {
            return None;
        }
        Self::new(u16::try_from(scan).ok()?, extended, down)
    }

    /// From Raw Input. `None` for the helper codes a keyboard sends around
    /// some keys, which the hook does not show.
    #[must_use]
    pub fn from_raw(code: u16, e0: bool, e1: bool, down: bool) -> Option<Self> {
        if e1 || (e0 && code == LEFT_SHIFT) {
            return None;
        }
        Self::new(code, e0, down)
    }

    fn new(scan: u16, extended: bool, down: bool) -> Option<Self> {
        if scan == 0 || scan >= OVERRUN {
            return None;
        }
        // The two views disagree about "extended" for these.
        let same = matches!(scan, RIGHT_SHIFT | NUM_LOCK_OR_PAUSE);
        let key = Key(scan | if extended && !same { EXTENDED } else { 0 });
        Some(Self { key, down })
    }

    pub(crate) fn of(key: u16, down: bool) -> Self {
        Self {
            key: Key(key),
            down,
        }
    }

    #[must_use]
    pub fn released(self) -> Self {
        Self {
            down: false,
            ..self
        }
    }

    pub(crate) fn is_left_ctrl(self) -> bool {
        self.key.0 == LEFT_CTRL
    }

    pub(crate) fn is_right_ctrl(self) -> bool {
        self.key.0 == LEFT_CTRL | EXTENDED
    }

    pub(crate) fn is_escape(self) -> bool {
        self.key.0 == ESCAPE
    }

    /// Scan code and "extended" to send the same key again, or `None` if a
    /// scan code alone does not make the same key.
    #[must_use]
    pub fn sendable(self) -> Option<(u16, bool)> {
        let scan = self.key.0 & !EXTENDED;
        let not = matches!(
            scan,
            NUM_LOCK_OR_PAUSE | PRINT_SCREEN | PRINT_SCREEN_WITH_ALT
        );
        (!not).then_some((scan, self.key.0 & EXTENDED != 0))
    }
}

/// How a keyboard is connected: all that is told about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    BuiltIn,
    Usb,
    Bluetooth,
    Remote,
    Other,
}

impl Bus {
    /// Reads it from the device name of Windows; the name itself is dropped.
    #[must_use]
    pub fn of(name: &str) -> Self {
        let name = name.to_ascii_uppercase();
        // The two are the Bluetooth services for keyboards, old and new.
        if name.contains("{00001124-") || name.contains("{00001812-") {
            Self::Bluetooth
        } else if name.contains("RDP") || name.contains("TERMINPUT") {
            Self::Remote
        } else if name.contains("ACPI#") {
            Self::BuiltIn
        } else if name.contains("HID#VID_") {
            Self::Usb
        } else {
            Self::Other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_views_of_one_key_are_equal() {
        // Scan code, extended for the hook, E0 for Raw Input.
        for (scan, hook, raw) in [
            (0x1e, false, false),
            (0x1d, true, true),
            (0x36, true, false),
            (0x45, true, false),
        ] {
            let left = Stroke::from_hook(scan, hook, true);
            let right = Stroke::from_raw(scan as u16, raw, false, true);
            assert!(left.is_some());
            assert_eq!(left, right, "{scan:#x}");
        }
    }

    #[test]
    fn helper_codes_are_no_strokes() {
        assert_eq!(Stroke::from_hook(0x21d, false, true), None);
        assert_eq!(Stroke::from_raw(0x2a, true, false, true), None);
        assert_eq!(Stroke::from_raw(0x1d, false, true, true), None);
        assert_eq!(Stroke::from_raw(0xff, false, false, true), None);
        assert_eq!(Stroke::from_hook(0, false, true), None);
    }

    #[test]
    fn printing_a_stroke_does_not_tell_the_key() {
        let a = Stroke::of(0x1e, true);
        let b = Stroke::of(0x30, true);
        assert_ne!(a, b);
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }

    #[test]
    fn a_bus_is_all_that_is_kept_of_a_name() {
        let cases = [
            (r"\\?\HID#VID_1234&PID_5678&MI_00#7&1&0&0#{884b}", Bus::Usb),
            (r"\\?\ACPI#PNP0303#4&1&0#{884b}", Bus::BuiltIn),
            (
                r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}&Dev_VID&02#8",
                Bus::Bluetooth,
            ),
            (r"\\?\Root#RDP_KBD#0000#{884b}", Bus::Remote),
            ("", Bus::Other),
        ];
        for (name, bus) in cases {
            assert_eq!(Bus::of(name), bus, "{name}");
        }
    }
}
