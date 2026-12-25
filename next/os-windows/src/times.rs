//! How long the hook takes, counted without a list of keys or moments.

use std::sync::atomic::{AtomicU64, Ordering};

use keyrx_engine::Micros;

/// The upper ends of the groups, in microseconds.
const ENDS: [Micros; 10] = [2, 5, 10, 20, 50, 100, 200, 500, 1_000, 10_000];

#[derive(Debug)]
pub struct Times {
    groups: [AtomicU64; ENDS.len() + 1],
    longest: AtomicU64,
}

impl Default for Times {
    fn default() -> Self {
        Self::new()
    }
}

impl Times {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            groups: [const { AtomicU64::new(0) }; ENDS.len() + 1],
            longest: AtomicU64::new(0),
        }
    }

    pub fn note(&self, took: Micros) {
        let group = ENDS.iter().position(|end| took <= *end);
        if let Some(group) = self.groups.get(group.unwrap_or(ENDS.len())) {
            group.fetch_add(1, Ordering::Relaxed);
        }
        self.longest.fetch_max(took, Ordering::Relaxed);
    }

    /// `<=2us 90, <=5us 9, ..., longest 13us`
    #[must_use]
    pub fn say(&self) -> String {
        let count = |group: &AtomicU64| group.load(Ordering::Relaxed);
        let ends = ENDS.iter().map(|end| format!("<={end}us"));
        let ends = ends.chain(["more".to_owned()]);
        let groups = ends.zip(&self.groups).filter(|(_, g)| count(g) > 0);
        let mut parts: Vec<_> = groups
            .map(|(end, g)| format!("{end} {}", count(g)))
            .collect();
        parts.push(format!("longest {}us", count(&self.longest)));
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_by_groups() {
        let times = Times::new();
        for took in [0, 2, 3, 1_000, 1_001, 20_000] {
            times.note(took);
        }
        let expected = "<=2us 2, <=5us 1, <=1000us 1, <=10000us 1, more 1, longest 20000us";
        assert_eq!(times.say(), expected);
    }
}
