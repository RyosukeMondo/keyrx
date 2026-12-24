//! Turns the pairs of a run into numbers. No line names a key.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::pair::{Hooked, Pair, Raw};
use crate::stroke::{Bus, Device};
use crate::Micros;

/// How long a hook might wait, in microseconds.
pub const LIMITS: [Micros; 5] = [500, 1_000, 2_000, 5_000, 10_000];

/// Everything one run saw.
#[derive(Default)]
pub struct Run {
    pub hooks: Vec<Hooked>,
    pub raws: Vec<Raw>,
    pub devices: Vec<(Device, Bus)>,
    /// The hook waited for Raw Input, so `named_after` means something.
    pub waited: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Numbers {
    pub strokes: usize,
    pub raw_first: usize,
    pub hook_first: usize,
    /// Strokes of the hook that Raw Input never told about.
    pub lost: usize,
    /// Per entry of [`LIMITS`]: strokes whose keyboard was known by then.
    pub in_time: [usize; 5],
    /// From the hook to Raw Input: least, middle, 95 %, most.
    pub delay: Option<[i64; 4]>,
}

impl Numbers {
    #[must_use]
    pub fn of(pairs: &[Pair], waited: bool) -> Self {
        let mut delays: Vec<i64> = pairs.iter().filter_map(Pair::delay).collect();
        delays.sort_unstable();
        let known = |pair: &Pair, limit: Micros| {
            let limit = i64::try_from(limit).unwrap_or(i64::MAX);
            if waited {
                let named = pair.hook.named_after.and_then(|n| i64::try_from(n).ok());
                named.is_some_and(|n| n <= limit)
            } else {
                pair.delay().is_some_and(|d| d <= limit)
            }
        };
        let raw_first = delays.iter().filter(|d| **d < 0).count();
        Self {
            strokes: pairs.len(),
            raw_first,
            hook_first: delays.len() - raw_first,
            lost: pairs.len() - delays.len(),
            in_time: LIMITS.map(|limit| pairs.iter().filter(|p| known(p, limit)).count()),
            delay: at_shares(&delays, [0, 50, 95, 100]),
        }
    }
}

fn at_shares(sorted: &[i64], shares: [usize; 4]) -> Option<[i64; 4]> {
    let last = sorted.len().checked_sub(1)?;
    let mut found = [0; 4];
    for (to, share) in found.iter_mut().zip(shares) {
        *to = *sorted.get(last * share / 100)?;
    }
    Some(found)
}

fn share(part: usize, all: usize) -> String {
    if all == 0 {
        return "none seen".to_owned();
    }
    let percent = 100.0 * part as f64 / all as f64;
    format!("{part} of {all} ({percent:.2} %)")
}

/// Does each mark of a driver belong to one keyboard, and each keyboard to one
/// mark? Counts the strokes that had a mark and those that broke the rule.
fn marks(pairs: &[Pair]) -> (usize, usize) {
    let mut by_tag = BTreeMap::new();
    let mut by_device = BTreeMap::new();
    let (mut marked, mut broken) = (0, 0);
    for pair in pairs {
        let Some(tag) = pair.hook.tag else { continue };
        marked += 1;
        let Some(device) = pair.raw.and_then(|r| r.device) else {
            continue;
        };
        let same = *by_tag.entry(tag).or_insert(device) == device
            && *by_device.entry(device).or_insert(tag) == tag;
        broken += usize::from(!same);
    }
    (marked, broken)
}

fn part(text: &mut String, title: &str, pairs: &[Pair], waited: bool) {
    let n = Numbers::of(pairs, waited);
    let _ = writeln!(text, "\n{title}: {} strokes", n.strokes);
    if n.strokes == 0 {
        return;
    }
    let _ = writeln!(
        text,
        "  Raw Input first      {}",
        share(n.raw_first, n.strokes)
    );
    let _ = writeln!(
        text,
        "  hook first           {}",
        share(n.hook_first, n.strokes)
    );
    let _ = writeln!(text, "  Raw Input never      {}", share(n.lost, n.strokes));
    if let Some([least, middle, most_of, most]) = n.delay {
        let _ = writeln!(
            text,
            "  hook to Raw Input    least {least}  middle {middle}  95% {most_of}  most {most} us"
        );
    }
    let how = if waited {
        "known while the hook waited"
    } else {
        "known after (the hook did not wait)"
    };
    let _ = writeln!(text, "  keyboard {how}:");
    for (limit, count) in LIMITS.iter().zip(n.in_time) {
        let ms = *limit as f64 / 1000.0;
        let _ = writeln!(
            text,
            "    within {ms:>4} ms     {}",
            share(count, n.strokes)
        );
    }
    let (marked, broken) = marks(pairs);
    let _ = writeln!(text, "  marked by a driver   {}", share(marked, n.strokes));
    if marked > 0 {
        let _ = writeln!(
            text,
            "  mark and keyboard disagree {}",
            share(broken, marked)
        );
    }
}

/// The text shown at the end of a run.
#[must_use]
pub fn text(run: &Run) -> String {
    let (pairs, unseen) = crate::pair::pair(&run.hooks, &run.raws);
    let mut text = String::from("Keyboards seen:\n");
    for (device, bus) in &run.devices {
        let mine = |p: &&Raw| p.device == Some(*device);
        let count = run.raws.iter().filter(mine).count();
        let _ = writeln!(text, "  number {} ({bus:?}): {count} strokes", device.0);
    }
    let (swallowed, passed): (Vec<Pair>, Vec<Pair>) =
        pairs.into_iter().partition(|p| p.hook.swallowed);
    part(&mut text, "Keys the hook let pass", &passed, run.waited);
    part(
        &mut text,
        "Keys the hook stopped and sent again",
        &swallowed,
        run.waited,
    );
    let sent = run.raws.iter().filter(|r| r.device.is_none()).count();
    let _ = writeln!(
        text,
        "\nRaw Input without a keyboard (sent by a program): {sent}"
    );
    let _ = writeln!(text, "Raw Input the hook never saw: {}", unseen.len());
    text
}

/// One line per stroke: time, order and keyboard number only.
#[must_use]
pub fn table(run: &Run) -> String {
    let (pairs, _) = crate::pair::pair(&run.hooks, &run.raws);
    let mut text = String::from("hook_us,delay_us,named_after_us,device,stopped,marked\n");
    let cell = |value: Option<String>| value.unwrap_or_default();
    for pair in pairs {
        let device = pair.raw.and_then(|r| r.device).map(|d| d.0.to_string());
        let _ = writeln!(
            text,
            "{},{},{},{},{},{}",
            pair.hook.at,
            cell(pair.delay().map(|d| d.to_string())),
            cell(pair.hook.named_after.map(|n| n.to_string())),
            cell(device),
            pair.hook.swallowed,
            pair.hook.tag.is_some(),
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::Stroke;

    fn stroke(at: Micros, delay: Option<i64>, tag: Option<u16>, device: u16) -> Pair {
        let stroke = Stroke::of(0x1e, true);
        Pair {
            hook: Hooked {
                at,
                stroke,
                swallowed: false,
                named_after: None,
                tag,
            },
            raw: delay.map(|d| Raw {
                at: at.saturating_add_signed(d),
                stroke,
                device: Some(Device(device)),
            }),
        }
    }

    #[test]
    fn numbers_of_a_known_case() {
        let pairs = [
            stroke(100_000, Some(-300), None, 1),
            stroke(200_000, Some(700), None, 1),
            stroke(300_000, Some(4_000), None, 1),
            stroke(400_000, None, None, 1),
        ];
        let n = Numbers::of(&pairs, false);
        assert_eq!((n.raw_first, n.hook_first, n.lost), (1, 2, 1));
        assert_eq!(n.in_time, [1, 2, 2, 3, 3]);
        assert_eq!(n.delay, Some([-300, 700, 700, 4_000]));
    }

    #[test]
    fn when_the_hook_waited_only_the_wait_counts() {
        let mut late = stroke(1_000, Some(10), None, 1);
        assert_eq!(Numbers::of(&[late], true).in_time, [0; 5]);
        late.hook.named_after = Some(900);
        assert_eq!(Numbers::of(&[late], true).in_time, [0, 1, 1, 1, 1]);
    }

    #[test]
    fn a_mark_that_moves_to_another_keyboard_is_counted() {
        let good = [
            stroke(1, Some(1), Some(1), 1),
            stroke(2, Some(1), Some(2), 2),
        ];
        assert_eq!(marks(&good), (2, 0));
        let bad = [
            stroke(1, Some(1), Some(1), 1),
            stroke(2, Some(1), Some(1), 2),
        ];
        assert_eq!(marks(&bad), (2, 1));
    }

    #[test]
    fn the_table_is_the_same_for_every_key() {
        let run = |key| Run {
            hooks: vec![Hooked {
                at: 5,
                stroke: Stroke::of(key, true),
                swallowed: false,
                named_after: None,
                tag: None,
            }],
            raws: vec![Raw {
                at: 9,
                stroke: Stroke::of(key, true),
                device: Some(Device(1)),
            }],
            ..Run::default()
        };
        assert_eq!(table(&run(0x1e)), table(&run(0x30)));
        assert_eq!(text(&run(0x1e)), text(&run(0x30)));
        assert!(table(&run(0x1e)).ends_with("5,4,,1,false,false\n"));
    }
}
