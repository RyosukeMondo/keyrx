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
    let mut settled = in_order(from, to);
    let mut left: Vec<T> = to.iter().rev().copied().collect();
    left.retain(|x| !settled.contains(x));
    while !left.is_empty() {
        // One that does not come behind something more general meanwhile: such
        // a place has no name.
        let good = |item: &T| {
            let (others, at) = goes_to(&seq, to, &settled, *item);
            let behind = others.get(at..).unwrap_or_default();
            usual(&others, *item) >= at && behind.iter().all(|y| usual(&[*item], *y) > 0)
        };
        let item = left.remove(left.iter().position(good).unwrap_or(0));
        let was = take(&mut seq, item);
        let (_, at) = goes_to(&seq, to, &settled, item);
        let now = Some(named(&seq, item, at, &usual));
        seq.insert(at, item);
        settled.push(item);
        // The steps before can have put it in its place.
        if was != now {
            steps.push(Moved { item, was, now });
        }
    }
    steps
}

/// What is there besides `item`, and its place: before the first one that has
/// its place already and follows it in `to`.
fn goes_to<T: Copy + Eq>(seq: &[T], to: &[T], settled: &[T], item: T) -> (Vec<T>, usize) {
    let others: Vec<T> = seq.iter().copied().filter(|x| *x != item).collect();
    let mut behind = to.iter().skip_while(|x| **x != item).skip(1);
    let next = behind.find(|x| settled.contains(x));
    let at = next.and_then(|n| others.iter().position(|x| x == n));
    let at = at.unwrap_or(others.len());
    (others, at)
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
