//! The watchdog, watching small shell scripts instead of a service.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use keyrx_host::beat::Beat;
use keyrx_host::fake::Limit;
use keyrx_host::platform::{Listener, Platform, Stop, Stream};
use keyrx_host::supervise::{Start, Supervisor, CANNOT_START};
use keyrx_host::trial::Block;
use keyrx_host::unix::Unix;

struct Told {
    starts: Vec<Start>,
    code: u8,
    /// What the files say at the end.
    crashes: Option<String>,
    block: Option<String>,
}

impl Told {
    fn counts(&self) -> Vec<u32> {
        self.starts.iter().map(|s| s.crashes).collect()
    }
}

/// Silence that ends a worker. Far more than the 0.1 s between two signs of
/// life: a busy computer stands still for a few tenths of a second.
const FREEZE: Duration = Duration::from_secs(1);

/// Runs one script after another; the last has to end well.
fn supervise_in(state: &Path, scripts: &[&str], good: u64) -> Told {
    supervise_on(&Unix, state, scripts, good)
}

fn supervise_on(
    platform: &'static dyn Platform,
    state: &Path,
    scripts: &[&str],
    good: u64,
) -> Told {
    let _limit = Limit::new();
    let starts = RefCell::new(Vec::new());
    let command = |start: &Start| {
        let script = scripts[starts.borrow().len()];
        starts.borrow_mut().push(start.clone());
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    };
    let good = Duration::from_millis(good);
    let mut supervisor = Supervisor::new(command, FREEZE, good, state, platform).unwrap();
    let code = supervisor.run().unwrap();
    drop(supervisor);
    let left = |file: &str| std::fs::read_to_string(state.join(file)).ok();
    Told {
        code,
        crashes: left("crashes"),
        block: left("block"),
        starts: starts.into_inner(),
    }
}

/// Returns the crashes each was told, the exit code and the count that was
/// left.
fn supervise(scripts: &[&str], before: &str, good: u64) -> (Vec<u32>, u8, String) {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("crashes"), before).unwrap();
    let told = supervise_in(folder.path(), scripts, good);
    (told.counts(), told.code, told.crashes.unwrap())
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
    let alive =
        "for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do printf .; sleep 0.1; done; exit 0";
    let (told, ..) = supervise(&["printf .; exec sleep 100", alive], "", 60_000);
    assert_eq!(told, [0, 1]);
    // 1 s of silence, 0.5 s of rest and 1.5 s of life, longer than the silence.
    let took = start.elapsed();
    assert!(took > Duration::from_millis(2_950), "{took:?}");
    assert!(took < Duration::from_secs(20), "not the 100 s: {took:?}");
}

#[test]
fn a_run_is_good_only_some_time_after_the_first_key() {
    let without_a_key = "printf .; sleep 0.1; printf .; exit 1";
    let with = "printf k; sleep 0.1; printf k; exit 1";
    let scripts = [without_a_key, without_a_key, with, "exit 0"];
    let (told, ..) = supervise(&scripts, "", 50);
    assert_eq!(told, [0, 1, 2, 1]);
}

/// Giving the keyboards back takes a while, or it hangs in the end.
#[test]
fn one_that_was_asked_to_end_has_time_and_is_not_started_again() {
    for end in ["sleep 0.5; exit 0", "exit 1", "exec sleep 100"] {
        let start = Instant::now();
        let (told, code, _) = supervise(&[&format!("printf .; printf SE; {end}")], "", 60_000);
        assert_eq!((told, code), (vec![0], 0), "{end}");
        assert!(start.elapsed() < Duration::from_secs(5), "{end}");
    }
}

#[test]
fn what_cannot_start_is_not_started_again() {
    let (told, code, left) = supervise(&["exit 78"], "2", 60_000);
    assert_eq!((told, code, left.as_str()), (vec![2], CANNOT_START, "2"));
}

#[test]
fn crashes_that_cannot_be_written_down_are_still_counted() {
    let folder = tempfile::tempdir().unwrap();
    // No file can take the place of a folder.
    std::fs::create_dir(folder.path().join("crashes")).unwrap();
    let told = supervise_in(folder.path(), &["exit 1", "exit 1", "exit 1", "exit 0"], 50);
    assert_eq!(told.counts(), [0, 1, 2, 3]);
    let why = |s: &Start| s.uncounted.clone().unwrap();
    assert!(told.starts.iter().all(|s| why(s).contains("crashes")));
}

#[test]
fn a_pause_survives_a_crash_of_either_process_but_not_a_good_end() {
    let folder = tempfile::tempdir().unwrap();
    let scripts = ["printf .R; printf .E; exit 1", "printf .E; exit 1"];
    let mut told = supervise_in(folder.path(), &[scripts[0], scripts[1], "exit 78"], 50);
    let blocks = |told: &Told| told.starts.iter().map(|s| s.block).collect::<Vec<_>>();
    let emergency = Some(Block::Emergency);
    assert_eq!(blocks(&told), [None, emergency, emergency]);
    assert_eq!(told.block.as_deref(), Some("E"), "for another watchdog");
    told = supervise_in(
        folder.path(),
        &["printf .P; exit 1", "printf .R; exit 0"],
        50,
    );
    assert_eq!(blocks(&told), [emergency, Some(Block::Paused)]);
    assert_eq!(told.block, None);
    told = supervise_in(folder.path(), &["exit 0"], 50);
    assert_eq!(blocks(&told), [None]);
    // Told by the last look at a hang.
    told = supervise_in(folder.path(), &["printf .L; exit 1", "exit 0"], 50);
    assert_eq!(blocks(&told), [None, Some(Block::KeysLost)]);
}

/// Another program holds every worker up, or the session ends at the moment
/// when a worker does.
struct Odd {
    held_up: bool,
    stop: Mutex<Option<Stop>>,
}

static HELD_UP: Odd = Odd {
    held_up: true,
    stop: Mutex::new(None),
};
static SESSION_ENDS: Odd = Odd {
    held_up: false,
    stop: Mutex::new(None),
};

impl Platform for Odd {
    fn held_up_by_another(&self) -> bool {
        self.held_up
    }
    fn usual_socket(&self) -> Option<PathBuf> {
        Unix.usual_socket()
    }
    fn listen(&self, at: &Path) -> Result<Box<dyn Listener>, String> {
        Unix.listen(at)
    }
    fn connect(&self, at: &Path) -> std::io::Result<Arc<dyn Stream>> {
        Unix.connect(at)
    }
    fn when_asked_to_stop(&self, stop: Stop) -> std::io::Result<()> {
        *self.stop.lock().unwrap() = Some(stop);
        Ok(())
    }
    fn beat(&self, freeze: Duration) -> std::io::Result<Box<dyn Beat>> {
        Unix.beat(freeze)
    }
    fn starting(&self, worker: &mut Command) {
        Unix.starting(worker);
    }
    fn ask_to_stop(&self, worker: &Child) {
        Unix.ask_to_stop(worker);
    }
    fn watching(&self) {}
    fn cleared(&self) {
        if let (false, Some(stop)) = (self.held_up, &*self.stop.lock().unwrap()) {
            stop();
        }
    }
    fn at_sign_in(&self, on: Option<bool>) -> Result<bool, String> {
        Unix.at_sign_in(on)
    }
    fn end_at_once(&self) -> ! {
        Unix.end_at_once()
    }
}

#[test]
fn ends_through_another_program_do_not_count_but_not_for_ever() {
    let folder = tempfile::tempdir().unwrap();
    let mut scripts = vec!["exit 1"; 12];
    scripts.push("exit 0");
    let told = supervise_on(&HELD_UP, folder.path(), &scripts, 60_000);
    let mut counts = vec![0; 11];
    counts.extend([1, 2]);
    assert_eq!(told.counts(), counts);
}

#[test]
fn a_worker_is_told_how_often_it_was_started_again_and_why() {
    let folder = tempfile::tempdir().unwrap();
    let scripts = ["exit 1", "printf .; exec sleep 100", "exit 0"];
    let told = supervise_in(folder.path(), &scripts, 60_000);
    let again: Vec<_> = told.starts.into_iter().map(|s| s.again).collect();
    let (crashed, frozen) = ("it crashed".to_owned(), "it was frozen".to_owned());
    assert_eq!(again, [None, Some((1, crashed)), Some((2, frozen))]);

    // It noticed the hang itself and said so before its end.
    let scripts = ["printf H; exit 1", "exit 0"];
    let told = supervise_in(folder.path(), &scripts, 60_000);
    let (_, why) = told.starts[1].again.clone().unwrap();
    assert_eq!(why, "it was frozen");

    let told = supervise_on(&HELD_UP, folder.path(), &["exit 1", "exit 0"], 60_000);
    let (_, why) = told.starts[1].again.clone().unwrap();
    assert!(why.contains("another program"), "{why}");
}

/// Windows ends all programs when the computer is switched off, in any order.
#[test]
fn a_worker_that_ends_with_the_session_has_not_crashed() {
    for (before, left) in [("0", "0"), ("2", "2"), ("5", "5")] {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("crashes"), before).unwrap();
        let told = supervise_on(&SESSION_ENDS, folder.path(), &["exit 1"], 60_000);
        assert_eq!(told.crashes.as_deref(), Some(left));
    }
}
