//! Puts the two views of each stroke together after the run.

use crate::correlator::TOO_OLD;
use crate::stroke::{Device, Stroke};
use crate::Micros;

/// What the hook knew about one stroke.
#[derive(Clone, Copy, Debug)]
pub struct Hooked {
    pub at: Micros,
    pub stroke: Stroke,
    /// The hook stopped the key and sent it again.
    pub swallowed: bool,
    /// How long the hook waited until Raw Input named the keyboard, if it did.
    pub named_after: Option<Micros>,
    /// Mark a driver put on the key, as a number of this run.
    pub tag: Option<u16>,
}

#[derive(Clone, Copy, Debug)]
pub struct Raw {
    pub at: Micros,
    pub stroke: Stroke,
    /// `None`: Windows named no keyboard, so a program sent the key.
    pub device: Option<Device>,
}

#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub hook: Hooked,
    pub raw: Option<Raw>,
}

impl Pair {
    /// Microseconds from the hook to Raw Input; negative if Raw Input was
    /// first.
    #[must_use]
    pub fn delay(&self) -> Option<i64> {
        let raw = self.raw?.at;
        let hook = self.hook.at;
        let apart = i64::try_from(raw.abs_diff(hook)).ok()?;
        Some(if raw < hook { -apart } else { apart })
    }
}

/// Matches equal strokes in order, at most [`TOO_OLD`] apart. Returns also the
/// messages of Raw Input from a keyboard that the hook never saw.
#[must_use]
pub fn pair(hooks: &[Hooked], raws: &[Raw]) -> (Vec<Pair>, Vec<Raw>) {
    let mut left: Vec<Raw> = raws
        .iter()
        .filter(|r| r.device.is_some())
        .copied()
        .collect();
    let pairs = hooks
        .iter()
        .map(|hook| {
            let fits = |r: &Raw| r.stroke == hook.stroke && r.at.abs_diff(hook.at) <= TOO_OLD;
            let raw = left.iter().position(fits).map(|at| left.remove(at));
            Pair { hook: *hook, raw }
        })
        .collect();
    (pairs, left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook(at: Micros, key: u16) -> Hooked {
        Hooked {
            at,
            stroke: Stroke::of(key, true),
            swallowed: false,
            named_after: None,
            tag: None,
        }
    }

    fn raw(at: Micros, key: u16, device: Option<u16>) -> Raw {
        Raw {
            at,
            stroke: Stroke::of(key, true),
            device: device.map(Device),
        }
    }

    #[test]
    fn delay_has_the_sign_of_the_order() {
        let (pairs, left) = pair(
            &[hook(1000, 1), hook(5000, 2)],
            &[raw(400, 1, Some(1)), raw(5300, 2, Some(1))],
        );
        let delays: Vec<_> = pairs.iter().map(Pair::delay).collect();
        assert_eq!(delays, [Some(-600), Some(300)]);
        assert!(left.is_empty());
    }

    #[test]
    fn a_lost_message_does_not_shift_the_later_ones() {
        let (pairs, left) = pair(
            &[hook(0, 1), hook(100_000, 1)],
            &[raw(100_200, 1, Some(1)), raw(300_000, 9, Some(1))],
        );
        let delays: Vec<_> = pairs.iter().map(Pair::delay).collect();
        assert_eq!(delays, [None, Some(200)]);
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn a_key_sent_by_a_program_is_no_view_of_a_real_one() {
        let (pairs, left) = pair(&[hook(0, 1)], &[raw(10, 1, None)]);
        assert!(pairs.iter().all(|p| p.raw.is_none()));
        assert!(left.is_empty());
    }
}
