//! What an event of macOS says about a key, as plain numbers.

use crate::keys::{Meaning, Place, CAPS_LOCK, FN, FN_IS_DOWN, MEDIA};

/// One event of a keyboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Raw {
    /// The keyboard, by its number in the registry; 0: macOS does not say.
    pub sender: u64,
    pub what: What,
    /// The modifiers that are down on all keyboards, by their bits.
    pub flags: u64,
    /// The kind of the keyboard (American, Japanese and so on), as macOS
    /// numbers it. It decides what a code types.
    pub layout: i64,
    /// A program made it: this one, or another.
    pub by_program: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Key {
        code: u16,
        down: bool,
        again: bool,
    },
    /// A modifier went down or up; only the flags say which of both.
    Modifier {
        code: u16,
    },
    /// By its `NX_KEYTYPE_*` number.
    Media {
        number: u16,
        down: bool,
        again: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Down,
    Up,
    /// The keyboard repeats this key, which is down.
    Again,
}

impl Raw {
    /// `None`: nothing for keyrx, so it passes as it is. That is the fn key,
    /// which changes what other keys say before anybody hears them; a media key
    /// without a name; and `CapsLock` when it was not borrowed, since macOS has
    /// switched its lamp already.
    #[must_use]
    pub fn read(&self, meaning: Meaning) -> Option<(Place, Kind)> {
        let kind = |down, again| match (down, again) {
            (true, false) => Kind::Down,
            (true, true) => Kind::Again,
            (false, _) => Kind::Up,
        };
        let (place, kind) = match self.what {
            What::Key { code, down, again } => (Place::of_code(code, meaning), kind(down, again)),
            What::Modifier { code } => {
                let place = Place::of_code(code, meaning);
                (place, kind(place.is_down_in(self.flags), false))
            }
            What::Media {
                number,
                down,
                again,
            } => {
                let place = Place(MEDIA | number & 0xFF);
                place.key()?;
                (place, kind(down, again))
            }
        };
        let is_lamp = matches!(self.what, What::Modifier { .. }) && place == CAPS_LOCK;
        (place != FN && !is_lamp).then_some((place, kind))
    }

    /// Whether the fn key is down now, if this event says it.
    #[must_use]
    pub const fn fn_key(&self) -> Option<bool> {
        match self.what {
            What::Modifier { code } if code == FN.0 => Some(self.flags & FN_IS_DOWN != 0),
            _ => None,
        }
    }
}

/// `data1` of an event for a media key (`NX_SUBTYPE_AUX_CONTROL_BUTTONS`).
#[must_use]
pub const fn media_of(data: i64) -> What {
    let state = (data >> 8) & 0xFF;
    What::Media {
        number: ((data >> 16) & 0xFF) as u16,
        down: state == 0x0A,
        again: data & 1 == 1,
    }
}

#[must_use]
pub const fn media_data(number: u16, down: bool, again: bool) -> i64 {
    let state = if down { 0x0A } else { 0x0B };
    ((number as i64) << 16) | (state << 8) | again as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(what: What, flags: u64) -> Option<(Place, Kind)> {
        let raw = Raw {
            sender: 0,
            what,
            flags,
            layout: 0,
            by_program: false,
        };
        raw.read(Meaning::default())
    }

    #[test]
    fn a_modifier_is_down_if_its_own_bit_says_so() {
        let shift = |code, flags| read(What::Modifier { code }, flags);
        assert_eq!(shift(0x3C, 0x2_0004), Some((Place(0x3C), Kind::Down)));
        // The left one is still down.
        assert_eq!(shift(0x3C, 0x2_0002), Some((Place(0x3C), Kind::Up)));
        assert_eq!(shift(FN.0, FN_IS_DOWN), None);
        assert_eq!(shift(CAPS_LOCK.0, 0x1_0000), None);
    }

    #[test]
    fn media_keys_are_read_as_they_are_written() {
        for (number, down, again) in [(0, true, false), (16, false, false), (1, true, true)] {
            let expected = What::Media {
                number,
                down,
                again,
            };
            assert_eq!(media_of(media_data(number, down, again)), expected);
        }
        // As a real key says it: play, down.
        assert_eq!(media_data(16, true, false), 0x10_0A00);
        assert_eq!(read(media_of(0x15_0A00), 0), None, "it has no name");
    }
}
