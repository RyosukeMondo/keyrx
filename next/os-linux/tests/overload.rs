//! The way out on a computer that has far too much to do.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::time::{Duration, SystemTime};

use keyrx_migrate::random::Random;
use pretend::service::{rules, Service};
use pretend::{pause, wait_until, Eyes, Pretend};

const HOLD: Duration = Duration::from_secs(5);

/// Escape is held a little shorter or longer than five seconds. What counts is
/// how long it was held, not when the service got to run. All times but those
/// of this test are of the kernel: when it handed the event on.
///
/// `ROUNDS=20 SEED=7`, and as much load beside it as wanted.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn escape_counts_by_how_long_it_was_held() {
    let number = |name| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let mut random = Random(number("SEED").unwrap_or(1));
    let mut k = Pretend::new("overload");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::start(&k, &rules("Escape = \"A\""));
    let mut out = service.output();
    for round in 0..number("ROUNDS").unwrap_or(2) {
        // Close to the limit and well after it, and never far too short.
        let hold = [4_700, 5_010, 5_060][usize::try_from(random.below(3)).unwrap()];
        let worker = service.worker();
        out.typed();
        plain.typed();
        let before = SystemTime::now();
        k.down("Escape");
        let after = SystemTime::now();
        pause(hold);
        let released = SystemTime::now();
        k.up("Escape");
        let at_least = released.duration_since(after).unwrap();
        let at_most = SystemTime::now().duration_since(before).unwrap();
        // The release comes out in every case, whoever sends it.
        wait_until("the release", || {
            let sent = out.look().iter().any(|s| s.2 == 0);
            sent || service.worker() != worker
        });
        pause(100);
        let mode = service.mode();
        let up = out.look().iter().find(|s| s.2 == 0).map(|s| s.0);
        let late = up.map(|up| up.duration_since(before + HOLD).unwrap_or_default());
        println!("round {round}: held {at_least:?}, {mode}, released {late:?} after 5 s");
        if service.worker() != worker {
            println!("round {round}: the watchdog ended the service meanwhile");
        } else if at_least >= HOLD {
            assert_eq!(mode, "emergency", "held {at_least:?}");
        } else if at_most < HOLD {
            assert_eq!(mode, "remapping", "held {at_most:?}");
        }
        service.ok(&["resume"]);
        service.wait_until_held();
    }
}
