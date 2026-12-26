//! What the window says about the service, held against the service itself. The
//! same statements are judged in the page by `tests/unit/truth.test.ts`.
#![allow(clippy::unwrap_used)]

#[path = "../../../../host/tests/common/mod.rs"]
mod common;

use std::sync::mpsc::channel;

use common::{profile, Bench};
use keyrx_host::orders::Order;
use keyrx_host::os::KeyboardId;
use keyrx_journal::What;

const SECOND: u64 = 1_000_000;

fn bench() -> (Bench, KeyboardId) {
    let mut b = Bench::new(Some(profile("work", "A = \"B\"")));
    let k = b.plug("kbd");
    (b, k)
}

fn tap(b: &mut Bench, k: KeyboardId, name: &str) {
    b.key(k, name, true);
    b.key(k, name, false);
}

/// How many presses are kept, under whichever rules they were typed.
fn kept(b: &mut Bench) -> usize {
    let (reply, taken) = channel();
    b.give(Order::Take(1, reply));
    let recorded = taken.recv().unwrap().unwrap();
    let before = recorded.before.into_iter().map(|(part, _)| part);
    let parts = before.chain([recorded.now]);
    let events = parts.flat_map(|part| part.recording.events);
    let pressed = |what: &What| matches!(what, What::Key { press: true, .. });
    events.filter(|e| pressed(&e.what)).count()
}

/// "About the last two minutes; older keys go one by one", also if nobody types.
#[test]
fn a_recording_keeps_two_minutes() {
    let (mut b, k) = bench();
    b.record(k);
    for _ in 0..6 {
        tap(&mut b, k, "C");
        b.pass(60 * SECOND);
    }
    assert_eq!(kept(&mut b), 2, "typed one and two minutes ago");
    b.pass(61 * SECOND);
    assert_eq!(kept(&mut b), 0);
    assert!(b.status().recording);
}

/// "After 10 minutes the recording ends and all of it is erased."
#[test]
fn a_recording_ends_after_ten_minutes() {
    let (mut b, k) = bench();
    b.record(k);
    let left = |b: &mut Bench| b.status().recording_seconds_left;
    assert!(left(&mut b).unwrap() <= 600.0);
    b.pass(599 * SECOND);
    assert!(b.status().recording);
    b.pass(2 * SECOND);
    assert!(!b.status().recording && left(&mut b).is_none());
}

/// "Changing the rules does not erase it."
#[test]
fn a_recording_goes_on_across_other_rules() {
    let (mut b, k) = bench();
    b.record(k);
    tap(&mut b, k, "C");
    assert_eq!(kept(&mut b), 1);
    let _news = b.try_out(profile("work", "A = \"C\""), 1);
    assert_eq!(kept(&mut b), 1);
    tap(&mut b, k, "C");
    b.pass(common::TRIAL);
    assert_eq!(kept(&mut b), 2, "nor does going back");
}

/// "What you type into the window is not in it."
#[test]
fn keys_of_a_field_that_listens_are_not_recorded() {
    let (mut b, k) = bench();
    b.record(k);
    b.give(Order::PlainKeys(true, 1));
    tap(&mut b, k, "C");
    b.give(Order::PlainKeys(false, 1));
    assert_eq!(kept(&mut b), 0);
    tap(&mut b, k, "C");
    assert_eq!(kept(&mut b), 1);
}
