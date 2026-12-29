//! How often a service that ended by itself is started again.

use std::time::{Duration, Instant};

/// How long it waits before each start, so often within [`WITHIN`]; after that it
/// stays off and the user is told. At first the old one may still be ending.
const WAITS: [Duration; 4] = [
    Duration::from_millis(300),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
];
const WITHIN: Duration = Duration::from_secs(600);

/// The service restarts its own worker; this is for the end of both.
#[derive(Default, Debug)]
pub struct Restarts {
    at: Vec<Instant>,
}

impl Restarts {
    /// How long to wait until it is started once more, which is then counted.
    /// `None`: it is not.
    pub fn wait(&mut self, now: Instant) -> Option<Duration> {
        self.at.retain(|at| now.duration_since(*at) < WITHIN);
        let wait = WAITS.get(self.at.len()).copied();
        if wait.is_some() {
            self.at.push(now);
        }
        wait
    }

    /// The user asked for it: counting begins anew.
    pub fn forget(&mut self) {
        self.at.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_that_always_ends_is_started_later_and_later_and_then_not() {
        let (start, mut restarts) = (Instant::now(), Restarts::default());
        let after = |seconds| start + Duration::from_secs(seconds);
        let waits: Vec<_> = (0..4).filter_map(|s| restarts.wait(after(s))).collect();
        assert_eq!(waits.len(), 4);
        assert!(waits.is_sorted_by(|a, b| a < b));
        // An old one that is still ending is gone by then.
        assert!(waits.iter().sum::<Duration>() > Duration::from_secs(20));
        assert_eq!(restarts.wait(after(15)), None);
        assert_eq!(restarts.wait(after(590)), None);
        assert!(restarts.wait(after(601)).is_some());
        restarts.forget();
        assert_eq!(restarts.wait(after(603)), Some(WAITS[0]));
    }
}
