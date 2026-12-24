//! The watchdog, watching small shell scripts instead of a service.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::cell::RefCell;
use std::process::Command;
use std::time::{Duration, Instant};

use keyrx_host::supervise::{Supervisor, CANNOT_START};

/// Runs one script after another; the last has to end well. Returns the
/// crashes each was told, the exit code and the count that was left.
fn supervise(scripts: &[&str], before: &str, good: u64) -> (Vec<u32>, u8, String) {
    let folder = tempfile::tempdir().unwrap();
    let count = folder.path().join("crashes");
    std::fs::write(&count, before).unwrap();
    let told = RefCell::new(Vec::new());
    let mut supervisor = Supervisor {
        command: |crashes| {
            let script = scripts[told.borrow().len()];
            told.borrow_mut().push(crashes);
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            command
        },
        freeze: Duration::from_millis(200),
        good: Duration::from_millis(good),
        count: count.clone(),
    };
    let code = supervisor.run().unwrap();
    drop(supervisor);
    let left = std::fs::read_to_string(count).unwrap();
    (told.into_inner(), code, left)
}

#[test]
fn crashes_in_a_row_are_counted_and_a_good_end_forgets_them() {
    let (told, code, left) = supervise(&["exit 1", "kill -9 $$", "exit 0"], "", 60_000);
    assert_eq!((told, code, left.as_str()), (vec![0, 1, 2], 0, "0"));
}

#[test]
fn after_too_many_only_a_good_run_forgets_them() {
    let (_, _, left) = supervise(&["exit 0"], "3", 60_000);
    assert_eq!(left, "3", "somebody only switched it off");
    let (_, _, left) = supervise(&["printf k; sleep 0.1; printf k; exit 0"], "3", 50);
    assert_eq!(left, "0");
}

#[test]
fn silence_ends_it_and_signs_of_life_do_not() {
    let start = Instant::now();
    let alive = "for i in 1 2 3 4 5 6; do printf .; sleep 0.1; done; exit 0";
    let (told, ..) = supervise(&["printf .; exec sleep 100", alive], "", 60_000);
    assert_eq!(told, [0, 1]);
    // 0.2 s of silence, 0.5 s of rest and 0.6 s of life.
    let took = start.elapsed();
    assert!(took > Duration::from_millis(1_250), "{took:?}");
    assert!(took < Duration::from_secs(4), "{took:?}");
}

#[test]
fn a_run_is_good_only_some_time_after_the_first_key() {
    let without_a_key = "printf .; sleep 0.1; printf .; exit 1";
    let with = "printf k; sleep 0.1; printf k; exit 1";
    let scripts = [without_a_key, without_a_key, with, "exit 0"];
    let (told, ..) = supervise(&scripts, "", 50);
    assert_eq!(told, [0, 1, 2, 1]);
}

#[test]
fn what_cannot_start_is_not_started_again() {
    let (told, code, left) = supervise(&["exit 78"], "2", 60_000);
    assert_eq!((told, code, left.as_str()), (vec![2], CANNOT_START, "2"));
}
