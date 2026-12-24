//! The only place that knows which key it is.
//!
//! The number of a key is needed for a moment, to find the two views of one
//! stroke and to notice the way out. It is private to this file and there is
//! no function that gives it out. `Stroke` cannot be printed or written: it
//! has no `Debug`, no `Display` and no serialisation, and must not get them.

/// One key going down or up.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Stroke {
    code: u16,
    down: bool,
}

/// Set in the scan code of the left Ctrl that Windows adds before AltGr. Raw
/// Input never shows it.
const MADE_UP: u32 = 0x200;
const RIGHT_SHIFT: u16 = 0x36;
const NUM_LOCK_OR_PAUSE: u16 = 0x45;
const LEFT_SHIFT: u16 = 0x2a;
const LEFT_CTRL: u16 = 0x1d;
const RIGHT_CTRL: u16 = LEFT_CTRL | EXTENDED;
const ESCAPE: u16 = 0x01;
const EXTENDED: u16 = 0x100;
const OVERRUN: u16 = 0xff;

impl Stroke {
    /// What forgotten strokes are overwritten with. No key has this number.
    pub(crate) const FORGOTTEN: Self = Self {
        code: 0,
        down: false,
    };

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
        let code = scan | if extended && !same { EXTENDED } else { 0 };
        Some(Self { code, down })
    }

    #[must_use]
    pub fn is_press(self) -> bool {
        self.down
    }
}

/// Notices both Ctrl keys and Esc. Keeps two yes-or-no answers, no key.
#[derive(Default)]
pub struct WayOut {
    left: bool,
    right: bool,
}

impl WayOut {
    /// Whether this stroke completes the way out.
    pub fn sees(&mut self, stroke: Stroke) -> bool {
        match stroke.code {
            LEFT_CTRL => self.left = stroke.down,
            RIGHT_CTRL => self.right = stroke.down,
            ESCAPE => return stroke.down && self.left && self.right,
            _ => {}
        }
        false
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// Finds out at compile time whether a type has a trait: the method of the
    /// type itself wins over the one every type gets from the trait below.
    struct Has<T>(std::marker::PhantomData<T>);
    trait No {
        fn printable(&self) -> bool {
            false
        }
    }
    impl<T> No for Has<T> {}
    impl<T: std::fmt::Debug> Has<T> {
        fn printable(&self) -> bool {
            true
        }
    }

    #[test]
    fn a_stroke_cannot_be_printed() {
        assert!(Has::<u16>(std::marker::PhantomData).printable());
        assert!(!Has::<Stroke>(std::marker::PhantomData).printable());
        assert!(!Has::<WayOut>(std::marker::PhantomData).printable());
    }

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
            assert!(left == right, "{scan:#x}");
        }
    }

    #[test]
    fn helper_codes_are_no_strokes() {
        assert!(Stroke::from_hook(0x21d, false, true).is_none());
        assert!(Stroke::from_raw(0x2a, true, false, true).is_none());
        assert!(Stroke::from_raw(0x1d, false, true, true).is_none());
        assert!(Stroke::from_raw(0xff, false, false, true).is_none());
        assert!(Stroke::from_hook(0, false, true).is_none());
    }

    #[test]
    fn only_both_ctrl_keys_and_esc_are_the_way_out() {
        let key = |scan, extended, down| Stroke::from_hook(scan, extended, down).unwrap();
        let (left, right) = (key(0x1d, false, true), key(0x1d, true, true));
        let esc = key(1, false, true);
        let mut out = WayOut::default();
        assert!(!out.sees(esc));
        assert!(!out.sees(left));
        assert!(!out.sees(esc));
        assert!(!out.sees(right));
        assert!(!out.sees(key(0x1e, false, true)));
        assert!(out.sees(esc));
        assert!(!out.sees(key(1, false, false)));
        out.sees(key(0x1d, false, false));
        assert!(!out.sees(esc));
    }
}
