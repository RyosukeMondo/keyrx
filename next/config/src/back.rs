//! Takes what was written into a file out of it again, when somebody else has
//! saved the file since: theirs stays, and every line that went comes back.
//!
//! It is a merge of three texts by lines. A merge of lines can be wrong about
//! what a file means, so the result is only given out if it says exactly what
//! the old text says with their changes made in it.

use crate::{apply, changes, parse, rebase};

/// Lines of a text that another one has instead of `old`.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Hunk<'t> {
    /// The lines of the text that both sides began with.
    old: std::ops::Range<usize>,
    new: Vec<&'t str>,
}

/// So many pairs of lines are compared at most.
const MOST: usize = 4_000_000;

/// `now` without what `wrote` changed in `was`: what comes of `was` when
/// whatever `now` has more than `wrote` is done to it. `None` if both touched
/// the same, or the result would not mean that.
#[must_use]
pub fn take_back(now: &str, wrote: &str, was: &str) -> Option<String> {
    if now == wrote {
        return Some(was.to_owned());
    }
    let base: Vec<&str> = wrote.split_inclusive('\n').collect();
    let theirs = hunks(&base, &now.split_inclusive('\n').collect::<Vec<_>>())?;
    let ours = hunks(&base, &was.split_inclusive('\n').collect::<Vec<_>>())?;
    // Two that begin in the same place can be put in either order.
    [true, false].into_iter().find_map(|old_first| {
        let text = merged(&base, &ours, &theirs, old_first)?;
        means(&text, now, wrote, was).then_some(text)
    })
}

/// Whether `text` says what `was` says, with what `now` changed in `wrote`.
fn means(text: &str, now: &str, wrote: &str, was: &str) -> bool {
    let read = |text| parse(text).ok();
    let (Some(text), Some(now), Some(wrote), Some(was)) =
        (read(text), read(now), read(wrote), read(was))
    else {
        return false;
    };
    let fitted = rebase(&changes(&wrote, &now), &was);
    let wanted = apply(&fitted.applies, &was);
    fitted.conflicts.is_empty() && wanted.is_ok_and(|w| changes(&text, &w).list.is_empty())
}

/// What to do to `base` to get `other`, by the longest common lines.
fn hunks<'t>(base: &[&str], other: &[&'t str]) -> Option<Vec<Hunk<'t>>> {
    let head = base.iter().zip(other).take_while(|(a, b)| a == b).count();
    let (a, b) = (base.get(head..)?, other.get(head..)?);
    let pairs = a.iter().rev().zip(b.iter().rev());
    let tail = pairs.take_while(|(a, b)| a == b).count();
    let (a, b) = (a.get(..a.len() - tail)?, b.get(..b.len() - tail)?);
    let mut found: Vec<Hunk> = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (same_a, same_b) in common(a, b)?.into_iter().chain([(a.len(), b.len())]) {
        if same_a > i || same_b > j {
            let new = b.get(j..same_b)?.to_vec();
            let old = head + i..head + same_a;
            found.push(Hunk { old, new });
        }
        (i, j) = (same_a + 1, same_b + 1);
    }
    Some(found)
}

/// The places of the most lines that are in both, in order.
fn common(a: &[&str], b: &[&str]) -> Option<Vec<(usize, usize)>> {
    let wide = b.len() + 1;
    let cells = (a.len() + 1).checked_mul(wide).filter(|&n| n <= MOST)?;
    // How many are common from here to the end.
    let mut most = vec![0_u32; cells];
    let get = |most: &[u32], i: usize, j: usize| most.get(i * wide + j).copied().unwrap_or(0);
    for (i, line) in a.iter().enumerate().rev() {
        for (j, other) in b.iter().enumerate().rev() {
            let best = if line == other {
                get(&most, i + 1, j + 1) + 1
            } else {
                get(&most, i + 1, j).max(get(&most, i, j + 1))
            };
            if let Some(cell) = most.get_mut(i * wide + j) {
                *cell = best;
            }
        }
    }
    let (mut i, mut j, mut found) = (0, 0, Vec::new());
    while let (Some(line), Some(other)) = (a.get(i), b.get(j)) {
        if line == other {
            found.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if get(&most, i + 1, j) >= get(&most, i, j + 1) {
            i += 1;
        } else {
            j += 1;
        }
    }
    Some(found)
}

/// Both sets of hunks in `base`; `None` if they change the same lines.
fn merged(base: &[&str], ours: &[Hunk], theirs: &[Hunk], old_first: bool) -> Option<String> {
    let mut all: Vec<(&Hunk, bool)> = ours.iter().map(|h| (h, !old_first)).collect();
    all.extend(theirs.iter().map(|h| (h, old_first)));
    // By where they begin; one that only puts in comes before one that takes.
    all.sort_by_key(|(h, second)| (h.old.start, !h.old.is_empty(), *second));
    all.dedup_by(|a, b| a.0 == b.0);
    let mut text = String::new();
    let mut push = |line: &str| {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(line);
    };
    let mut at = 0;
    for (hunk, _) in all {
        if hunk.old.start < at {
            return None;
        }
        base.get(at..hunk.old.start)?.iter().for_each(|l| push(l));
        hunk.new.iter().for_each(|l| push(l));
        at = hunk.old.end;
    }
    base.get(at..)?.iter().for_each(|l| push(l));
    Some(text)
}
