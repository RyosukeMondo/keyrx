//! Recording begins only when somebody at the keyboard agrees.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use common::{profile, Bench};
use keyrx_host::notice::{Notices, Show, Showing, Text};
use keyrx_host::orders::{NoRecord, Order, RecordNews};
use keyrx_host::os::KeyboardId;
use keyrx_host::protocol::{Presence, Refused};
const WAITS: RecordNews = RecordNews::Waits { notice: false };
const BEGAN: RecordNews = RecordNews::Began { seconds: 600.0 };

fn bench() -> (Bench, KeyboardId) {
    let mut b = Bench::new(Some(profile("ab", r#"A = "B""#)));
    let k = b.plug("kbd");
    (b, k)
}

fn events(b: &mut Bench) -> usize {
    b.take(1).unwrap().events.len()
}

#[test]
fn both_keys_for_a_second_begin_it_and_are_not_typed() {
    for order in [["Enter", "Space"], ["Space", "Enter"]] {
        let (mut b, k) = bench();
        let news = b.ask_to_record(1).unwrap();
        b.pass(10_000_000);
        b.key(k, order[0], true);
        b.pass(100_000);
        b.key(k, order[1], true);
        b.pass(999_000);
        assert!(!b.status().recording);
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [WAITS]);
        b.pass(1_000);
        assert!(b.status().recording);
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [BEGAN]);
        for name in order {
            b.key(k, name, false);
        }
        assert_eq!(b.typed(), "", "nothing of it reaches a program");
        assert_eq!(events(&mut b), 0, "nor the recording");
        for press in [true, false] {
            b.key(k, "Enter", press);
        }
        assert_eq!(b.typed(), "+Enter -Enter", "and they work again");
    }
}

#[test]
fn nothing_else_begins_it_and_no_key_is_lost() {
    type Act = fn(&mut Bench, KeyboardId);
    let acts: [(&str, Act, &str); 7] = [
        ("a tap", |b, k| tap(b, k, "Enter"), "+Enter -Enter"),
        (
            "one of them alone",
            |b, k| hold(b, k, "Enter"),
            "+Enter -Enter",
        ),
        ("the other", |b, k| hold(b, k, "Space"), "+Space -Space"),
        ("too short", both, "+Enter +Space -Space -Enter"),
        (
            "late by a moment, seen even later",
            |b, k| {
                b.key(k, "Enter", true);
                b.key(k, "Space", true);
                b.computer.pass(999_000);
                b.computer.key(k, common::key("Space"), false);
                b.computer.pass(500_000);
                b.turn();
                b.key(k, "Enter", false);
            },
            "+Enter +Space -Space -Enter",
        ),
        (
            "a key is down already",
            |b, k| {
                b.key(k, "C", true);
                both_for(b, k, 2_000_000);
                b.key(k, "C", false);
            },
            "+C +Enter +Space -Space -Enter -C",
        ),
        (
            "typing on",
            |b, k| {
                b.key(k, "Enter", true);
                tap(b, k, "A");
                b.key(k, "Enter", false);
            },
            "+Enter +B -B -Enter",
        ),
    ];
    for (name, act, typed) in acts {
        let (mut b, k) = bench();
        let news = b.ask_to_record(1).unwrap();
        act(&mut b, k);
        assert_eq!(b.typed(), typed, "{name}");
        assert!(!b.status().recording, "{name}");
        b.pass(15_000_000);
        let news: Vec<_> = news.try_iter().collect();
        assert_eq!(news, [WAITS, RecordNews::Refused(Refused::Time)], "{name}");
        assert_eq!(b.typed(), "", "{name}");
    }
}

fn tap(b: &mut Bench, k: KeyboardId, name: &str) {
    b.key(k, name, true);
    b.pass(50_000);
    b.key(k, name, false);
}

fn hold(b: &mut Bench, k: KeyboardId, name: &str) {
    b.key(k, name, true);
    b.pass(3_000_000);
    b.key(k, name, false);
}

fn both(b: &mut Bench, k: KeyboardId) {
    both_for(b, k, 900_000);
}

fn both_for(b: &mut Bench, k: KeyboardId, time: u64) {
    b.key(k, "Enter", true);
    b.key(k, "Space", true);
    b.pass(time);
    b.key(k, "Space", false);
    b.key(k, "Enter", false);
}

#[test]
fn whatever_ends_the_waiting_types_the_key_that_was_kept() {
    type End = fn(&mut Bench);
    let ends: [(End, Refused); 6] = [
        (|b| b.give(Order::RecordOff), Refused::Asked),
        (|b| b.give(Order::Gone(1)), Refused::Asked),
        (|b| b.give(Order::Locked), Refused::Away),
        (|b| b.give(Order::Session(Presence::Away)), Refused::Away),
        (|b| b.give(Order::Pause), Refused::Stopped),
        (|b| b.give(Order::PlainKeys(true, 9)), Refused::Stopped),
    ];
    for (at, (end, why)) in ends.into_iter().enumerate() {
        let (mut b, k) = bench();
        let news = b.ask_to_record(1).unwrap();
        b.key(k, "Enter", true);
        assert_eq!(b.typed(), "");
        end(&mut b);
        b.key(k, "Enter", false);
        assert!(b.typed().starts_with("+Enter -Enter"), "end {at}");
        assert_eq!(news.try_iter().last(), Some(RecordNews::Refused(why)));
        assert_eq!(b.status().record_seconds_left, None);
    }
}

#[test]
fn it_is_refused_at_once_when_nobody_could_confirm() {
    let refused = |b: &mut Bench| b.ask_to_record(1).err();
    let (mut b, k) = bench();
    b.give(Order::Session(Presence::Away));
    assert_eq!(refused(&mut b), Some(NoRecord::Away));
    b.give(Order::Session(Presence::Unknown));
    assert_eq!(refused(&mut b), Some(NoRecord::Unknown));
    b.give(Order::Session(Presence::Present));
    b.give(Order::Pause);
    assert_eq!(refused(&mut b), Some(NoRecord::NoKeyboard));
    b.give(Order::Resume);
    let _first = b.ask_to_record(1).unwrap();
    assert_eq!(b.ask_to_record(2).err(), Some(NoRecord::Busy));
    b.computer.unplug(k);
    b.give(Order::RecordOff);
    assert_eq!(refused(&mut b), Some(NoRecord::NoKeyboard));
}

#[test]
fn without_logind_it_needs_permission_when_the_service_starts() {
    let ab = profile("ab", r#"A = "B""#);
    let mut b = Bench::with(Some(ab), |s| s.record_without_session = true);
    let k = b.plug("kbd");
    b.give(Order::Session(Presence::Unknown));
    b.record(k);
}

/// A key with a second meaning after 200 ms, held for `time` while a program
/// waits for the confirmation.
fn held_space(time: u64) -> String {
    let space = r#"Space = { tap = "Space", hold = "LCtrl", after = 200 }"#;
    let mut b = Bench::new(Some(profile("space", space)));
    let k = b.plug("kbd");
    b.ask_to_record(1).unwrap();
    b.key(k, "Space", true);
    b.pass(time);
    b.key(k, "Space", false);
    b.pass(1_000_000);
    b.typed()
}

#[test]
fn a_kept_key_counts_from_when_it_was_pressed() {
    assert_eq!(held_space(190_000), "+Space -Space");
    for time in [
        210_000, 250_000, 299_000, 301_000, 350_000, 499_000, 501_000,
    ] {
        assert_eq!(held_space(time), "+LCtrl -LCtrl", "{time} us");
    }
}

#[test]
fn a_recording_belongs_to_whoever_asked() {
    let (mut b, k) = bench();
    let news = b.ask_to_record(1).unwrap();
    b.confirm(k);
    b.key(k, "A", true);
    b.key(k, "A", false);
    assert_eq!(b.take(1).unwrap().events.len(), 2);
    assert_eq!(b.take(2), None, "another program reads nothing");
    assert_eq!(b.ask_to_record(2).err(), Some(NoRecord::Taken));
    assert_eq!(b.status().recording_for.as_deref(), Some("program 1"));
    b.give(Order::Gone(2));
    assert!(b.status().recording);
    // It ends with its program.
    b.give(Order::Gone(1));
    let status = b.status();
    assert!(!status.recording && status.recording_for.is_none());
    assert_eq!(b.take(1), None);
    let ended = RecordNews::Ended(Refused::Asked);
    assert_eq!(news.try_iter().collect::<Vec<_>>(), [WAITS, BEGAN, ended]);
}

#[test]
fn it_ends_after_ten_minutes_unless_it_is_confirmed_again() {
    let (mut b, k) = bench();
    let news = b.ask_to_record(1).unwrap();
    b.confirm(k);
    b.pass(400_000_000);
    b.key(k, "A", true);
    b.key(k, "A", false);
    assert_eq!(news.try_iter().collect::<Vec<_>>(), [WAITS, BEGAN]);
    let again = b.ask_to_record(1).unwrap();
    b.confirm(k);
    assert_eq!(again.try_iter().collect::<Vec<_>>(), [WAITS, BEGAN]);
    assert_eq!(events(&mut b), 2, "nothing was forgotten");
    b.pass(590_000_000);
    assert!(b.status().recording);
    // Nobody confirms it this time: it goes on until its end.
    let refused = b.ask_to_record(1).unwrap();
    b.pass(5_000_000);
    assert!(b.status().recording && b.status().record_seconds_left.is_some());
    b.pass(5_000_000);
    assert!(!b.status().recording);
    let time = RecordNews::Refused(Refused::Time);
    assert_eq!(refused.try_iter().collect::<Vec<_>>(), [WAITS, time]);
    let ended = RecordNews::Ended(Refused::Time);
    assert_eq!(again.try_iter().collect::<Vec<_>>(), [ended]);
}

#[test]
fn after_each_refusal_nobody_can_ask_for_longer() {
    let (mut b, k) = bench();
    let mut rests = Vec::new();
    for owner in 0..10 {
        let _news = b.ask_to_record(owner).unwrap();
        b.pass(15_000_000);
        let Some(NoRecord::Rest { seconds }) = b.ask_to_record(99).err() else {
            panic!("it can ask again at once");
        };
        rests.push(seconds);
        b.pass(300_000_000);
        b.pass(1);
    }
    let expected = [2, 4, 8, 16, 32, 64, 128, 256, 300, 300].map(f64::from);
    assert_eq!(rests, expected);
    // Somebody agrees, or nobody asks for a long time: all is forgotten.
    b.record(k);
    b.give(Order::RecordOff);
    assert!(b.ask_to_record(1).is_ok(), "ending one is no refusal");
    b.give(Order::RecordOff);
    let rest = NoRecord::Rest { seconds: 2.0 };
    assert_eq!(b.ask_to_record(1).err(), Some(rest));
}

type Shown = Arc<Mutex<Vec<Option<Text>>>>;

/// With a screen that shows messages, or fails to.
fn with_screen(works: bool) -> (Bench, KeyboardId, Shown) {
    static SHOWN: Mutex<Vec<Shown>> = Mutex::new(Vec::new());
    static ONE: Mutex<()> = Mutex::new(());
    // `Showing` is a plain function, so the place to write to is global.
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let shown = Shown::default();
    SHOWN.lock().unwrap().push(Arc::clone(&shown));
    fn screen(works: bool) -> Show {
        let shown = SHOWN.lock().unwrap().pop().unwrap();
        Box::new(move |text| {
            shown.lock().unwrap().push(text.cloned());
            works
        })
    }
    let showing: Showing = if works {
        || screen(true)
    } else {
        || screen(false)
    };
    let mut b = Bench::new(Some(profile("ab", r#"A = "B""#)));
    let desk = b.desk.clone();
    let told = move |number, shown| {
        desk.give(Order::Noticed(number, shown));
    };
    let notices = Notices::start(showing, told).unwrap();
    // The thread takes its place before the next test puts one there.
    let start = Instant::now();
    while !SHOWN.lock().unwrap().is_empty() {
        assert!(start.elapsed() < common::LIMIT);
        std::thread::yield_now();
    }
    b.service = b.service.with_notices(notices);
    let k = b.plug("kbd");
    (b, k, shown)
}

/// Waits until `count` messages were shown, and tells the loop.
fn wait_for(b: &mut Bench, shown: &Shown, count: usize) -> Vec<Option<Text>> {
    let start = Instant::now();
    loop {
        let now = shown.lock().unwrap().clone();
        if now.len() >= count {
            std::thread::sleep(Duration::from_millis(20));
            b.turn();
            return now;
        }
        assert!(start.elapsed() < common::LIMIT, "{now:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn keyrx_says_itself_who_asks_and_who_records() {
    let (mut b, k, shown) = with_screen(true);
    let news = b.ask_to_record(1).unwrap();
    let texts = wait_for(&mut b, &shown, 1);
    let asks = texts[0].clone().unwrap();
    assert!(asks.body.contains("program 1") && asks.body.contains("ALLOWS"));
    let waits = RecordNews::Waits { notice: true };
    assert_eq!(news.try_iter().collect::<Vec<_>>(), [waits]);
    assert_eq!(b.status().recording_notice, Some(true));
    b.confirm(k);
    let texts = wait_for(&mut b, &shown, 2);
    assert!(texts[1].clone().unwrap().title.contains("is recording"));
    assert_eq!(b.status().recording_notice, Some(true));
    b.key(k, "Pause", true);
    assert_eq!(wait_for(&mut b, &shown, 3)[2], None, "taken away");
    assert_eq!(b.status().recording_notice, None);
    // Also when nobody agreed.
    b.ask_to_record(1).unwrap();
    b.give(Order::Gone(1));
    let texts = wait_for(&mut b, &shown, 5);
    assert!(texts[3].is_some() && texts[4].is_none());
}

#[test]
fn it_is_told_when_nothing_can_be_shown() {
    let (mut b, _, shown) = with_screen(false);
    let news = b.ask_to_record(1).unwrap();
    wait_for(&mut b, &shown, 1);
    assert_eq!(news.try_iter().collect::<Vec<_>>(), [WAITS]);
    assert_eq!(b.status().recording_notice, Some(false));
}
