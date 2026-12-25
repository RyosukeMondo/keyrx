//! Which keyboard a key comes from. This is the only place that knows.
//!
//! Windows does not say it to a hook, but an extra driver can write a number
//! into `dwExtraInfo`. Two are understood, kbdaddid and the test driver of this
//! repository; `docs/rebuild/24-windows-keyboards.md`, "Two marks, one way in",
//! has the table this is made from. Never a guess: what is not certain is said
//! to be so, and then only rules for every keyboard apply.

pub mod theirs;

/// The number of a test driver of our own: `0x4B58nnnn`, n from 1.
const OUR_TAG: u32 = 0x4B58;

/// A keyboard that a driver marks.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Marked {
    pub by: Driver,
    pub number: u16,
    /// What a pattern of a profile can match; the first is for people.
    pub names: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Driver {
    /// `next/windows-driver`: the lower half is the number.
    Ours,
    /// The upper half is the number.
    KbdAddId,
}

/// Where a key is from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum From {
    /// The one at this place of the list.
    Keyboard(usize),
    NoMark,
    /// Several keyboards have this number.
    NotSure,
}

/// The keyboard of a key with this `dwExtraInfo`. The value does not say whose
/// mark it is, so only numbers of keyboards that are in the list count.
#[must_use]
pub fn from(extra: usize, injected: bool, list: &[Marked]) -> From {
    // A program can write any number.
    if injected {
        return From::NoMark;
    }
    // Windows may have widened the 32 bits with or without a sign.
    let value = (extra & 0xFFFF_FFFF) as u32;
    if let Some(number) = our_number(extra) {
        let found = find(list, Driver::Ours, number);
        if found != From::NoMark {
            return found;
        }
    }
    match (value >> 16) as u16 {
        0 => From::NoMark,
        number => find(list, Driver::KbdAddId, number),
    }
}

/// `next/windows-driver/keyrx_mark.h`, `KeyrxNumberIn`.
fn our_number(extra: usize) -> Option<u16> {
    let value = u32::try_from(extra).ok()?;
    let number = (value & 0xFFFF) as u16;
    (value >> 16 == OUR_TAG && number != 0).then_some(number)
}

fn find(list: &[Marked], by: Driver, number: u16) -> From {
    let ours = |marked: &Marked| marked.by == by && marked.number == number;
    let mut found = (0..).zip(list).filter(|(_, marked)| ours(marked));
    match (found.next(), found.next()) {
        (None, _) => From::NoMark,
        (Some((at, _)), None) => From::Keyboard(at),
        _ => From::NotSure,
    }
}

/// What a key event tells about its keyboard.
pub trait Marks: Send {
    /// The keyboard of a key with this `dwExtraInfo`.
    fn keyboard(&self, extra: usize, injected: bool) -> From;

    /// Why rules for one keyboard are off, in words for the user.
    fn why_not(&self) -> Option<&'static str>;
}

/// There is no driver.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoDriver;

impl Marks for NoDriver {
    fn keyboard(&self, _: usize, _: bool) -> From {
        From::NoMark
    }

    fn why_not(&self) -> Option<&'static str> {
        Some(
            "Windows does not say which keyboard a key is from; rules for single keyboards need \
             an extra driver, everything else works",
        )
    }
}

#[cfg(test)]
mod tests;
