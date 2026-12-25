//! Recording begins only when somebody at the keyboard agrees.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use std::sync::mpsc::channel;

use common::{profile, Bench};
use keyrx_host::orders::{NoRecord, Order, RecordNews};
use keyrx_host::os::KeyboardId;
use keyrx_host::protocol::{Presence, Refused};
use keyrx_journal::Reveals;

use RecordNews::{Began, Waits};

fn bench() -> (Bench, KeyboardId) {
    let mut b = Bench::new(Some(profile("ab", r#"A = "B""#)));
    let k = b.plug("kbd");
    (b, k)
}

fn events(b: &mut Bench) -> usize {
    let (reply, taken) = channel();
    b.give(Order::Take(Reveals::AllKeys, reply));
    taken.recv().unwrap().unwrap().0.events.len()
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
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [Waits]);
        b.pass(1_000);
        assert!(b.status().recording);
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [Began]);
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
        assert_eq!(news, [Waits, RecordNews::Refused(Refused::Time)], "{name}");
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
        assert_eq!(news.iter().last(), Some(RecordNews::Refused(why)));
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
