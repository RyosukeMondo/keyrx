//! How often a service that ended by itself is started again.

use std::time::{Duration, Instant};

/// So often within [`WITHIN`]; then it stays off and the user is told.
const MOST: usize = 3;
const WITHIN: Duration = Duration::from_secs(600);

/// The service restarts its own worker; this is for the end of both.
#[derive(Default, Debug)]
pub struct Restarts {
    at: Vec<Instant>,
}

impl Restarts {
    /// Whether it may be started once more, which is then counted.
    pub fn may(&mut self, now: Instant) -> bool {
        self.at.retain(|at| now.duration_since(*at) < WITHIN);
        let may = self.at.len() < MOST;
        if may {
            self.at.push(now);
        }
        may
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
    fn a_service_that_always_ends_is_not_started_for_ever() {
        let (start, mut restarts) = (Instant::now(), Restarts::default());
        let after = |seconds| start + Duration::from_secs(seconds);
        assert!([0, 5, 10].into_iter().all(|s| restarts.may(after(s))));
        assert!(!restarts.may(after(15)) && !restarts.may(after(590)));
        assert!(restarts.may(after(601)));
        assert!(!restarts.may(after(602)));
        restarts.forget();
        assert!(restarts.may(after(603)));
    }
}
