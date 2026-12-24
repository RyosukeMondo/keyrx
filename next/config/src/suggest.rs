//! "Did you mean ...?" for misspelt names.

/// The candidate closest to `word`, if one is close enough to be a typo.
pub fn closest<'a>(word: &str, candidates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let word = word.to_ascii_lowercase();
    candidates
        .map(|c| (distance(&word, &c.to_ascii_lowercase()), c))
        .min_by_key(|&(d, _)| d)
        .filter(|&(d, _)| d <= 1 + word.chars().count() / 4 && d < word.chars().count())
        .map(|(_, c)| c)
}

/// Edits to get from `a` to `b`; swapping two neighbours is one edit.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            let at = |row: &[usize], j: usize| row.get(j).copied().unwrap_or(usize::MAX - 1);
            let mut best = (at(&last, j) + usize::from(x != y))
                .min(at(&last, j + 1) + 1)
                .min(at(&row, j) + 1);
            let swapped = i > 0 && j > 0 && a.get(i - 1) == Some(y) && b.get(j - 1) == Some(x);
            if swapped {
                best = best.min(at(&before, j - 1) + 1);
            }
            row.push(best);
        }
        before = std::mem::replace(&mut last, row);
    }
    last.last().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::closest;

    #[test]
    fn typos() {
        let keys = ["Escape", "Enter", "CapsLock"];
        assert_eq!(closest("Esacpe", keys.into_iter()), Some("Escape"));
        assert_eq!(closest("capslock", keys.into_iter()), Some("CapsLock"));
        assert_eq!(closest("Hyper", keys.into_iter()), None);
        assert_eq!(closest("1", ["A"].into_iter()), None);
        assert_eq!(closest("nva", ["nav", "game"].into_iter()), Some("nav"));
    }
}
