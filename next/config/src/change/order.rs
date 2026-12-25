//! How one order becomes another by taking out and putting in single things.

/// Something that comes, goes, or gets another place. `Some(None)` is the usual
/// place, `Some(Some(x))` the one before `x`.
#[derive(Debug)]
pub struct Moved<T> {
    pub item: T,
    pub was: Option<Option<T>>,
    pub now: Option<Option<T>>,
}

/// The steps from `from` to `to`. What goes comes first. `usual` tells where
/// something is put if nothing is said.
pub fn steps<T: Copy + Eq>(
    from: &[T],
    to: &[T],
    usual: impl Fn(&[T], T) -> usize,
) -> Vec<Moved<T>> {
    if from == to {
        return Vec::new();
    }
    let mut seq = from.to_vec();
    let take = |seq: &mut Vec<T>, item: T| {
        let at = seq.iter().position(|x| *x == item)?;
        seq.remove(at);
        Some(named(seq, item, at, &usual))
    };
    let mut steps = Vec::new();
    for &item in from.iter().rev().filter(|x| !to.contains(x)) {
        let was = take(&mut seq, item);
        steps.push(Moved {
            item,
            was,
            now: None,
        });
    }
    let stays = in_order(from, to);
    let mut next: Option<T> = None;
    for &item in to.iter().rev() {
        if !stays.contains(&item) {
            let was = take(&mut seq, item);
            let at = next.and_then(|n| seq.iter().position(|x| *x == n));
            let at = at.unwrap_or(seq.len());
            let now = Some(named(&seq, item, at, &usual));
            seq.insert(at, item);
            steps.push(Moved { item, was, now });
        }
        next = Some(item);
    }
    steps
}

/// How the place `at` is told: by what follows, if it is not the usual one.
fn named<T: Copy>(seq: &[T], item: T, at: usize, usual: impl Fn(&[T], T) -> usize) -> Option<T> {
    if usual(seq, item) == at {
        None
    } else {
        seq.get(at).copied()
    }
}

/// The most things that are in both and in the same order.
fn in_order<T: Copy + Eq>(from: &[T], to: &[T]) -> Vec<T> {
    // For each length, the end of the row that ends earliest in `from`.
    let mut ends: Vec<(usize, usize)> = Vec::new();
    let mut before: Vec<(T, Option<usize>)> = Vec::new();
    for &item in to {
        let Some(place) = from.iter().position(|x| *x == item) else {
            continue;
        };
        let length = ends.partition_point(|&(end, _)| end < place);
        let link = length.checked_sub(1).and_then(|l| ends.get(l));
        before.push((item, link.map(|&(_, at)| at)));
        let end = (place, before.len() - 1);
        match ends.get_mut(length) {
            Some(longer) => *longer = end,
            None => ends.push(end),
        }
    }
    let mut row = Vec::new();
    let mut at = ends.last().map(|&(_, at)| at);
    while let Some(&(item, link)) = at.and_then(|at| before.get(at)) {
        row.push(item);
        at = link;
    }
    row
}
