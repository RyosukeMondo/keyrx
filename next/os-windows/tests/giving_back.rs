//! The keyboard goes back to the other programs: no key is lost, and none
//! overtakes another.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::{place, Bench};
use keyrx_engine::Key;
use keyrx_host::os::Signal;
use keyrx_host::Os as _;
use keyrx_os_windows::board::Board;
use keyrx_os_windows::drivers::Seen;
use keyrx_os_windows::fake::Pc;
use keyrx_os_windows::os::Windows;

#[test]
fn what_was_typed_just_before_it_is_given_back_is_not_lost() {
    let pc = Pc::default();
    pc.pass(10_000_000);
    let front = std::sync::Arc::clone(&pc.front);
    let board: &'static Board = Box::leak(Box::default());
    let mut os = Windows::new(pc.clone(), front, board, Seen::default());
    let id = os.keyboards().unwrap()[0].id;
    os.take(id).unwrap();
    for (key, down) in [("A", true), ("A", true), ("A", false), ("B", true)] {
        pc.key(place(key), down);
    }
    // The loop did not look yet, and the hook gave them to nobody.
    assert!(pc.typed().is_empty());
    let last: Vec<_> = os.let_go(id).into_iter().map(|(_, s)| s).collect();
    let key = |name, press| Signal::Key {
        key: Key::from_name(name).unwrap(),
        press,
    };
    assert_eq!(last, [key("A", true), key("A", false), key("B", true)]);
    // The host still sends these, so the next ones wait behind them.
    pc.key(place("B"), false);
    pc.key(place("C"), true);
    pc.key(place("C"), true);
    assert!(pc.typed().is_empty());
    os.is_given_back();
    let c = (place("C"), true);
    assert_eq!(pc.typed(), [c, c], "B was up for the programs already");
    assert!(board.held().is_empty(), "the hand holds C, not keyrx");
    pc.key(place("C"), false);
    pc.key(place("D"), true);
    assert_eq!(pc.typed(), [(place("C"), false), (place("D"), true)]);
}

/// The loop had not read them yet when the lock screen came.
#[test]
fn what_was_typed_just_before_the_lock_is_not_lost() {
    let mut b = Bench::new("A = \"B\"");
    for down in [true, false] {
        b.pc.key(place("A"), down);
    }
    b.pc.lock(false);
    b.turn();
    assert_eq!(b.typed(), "+B -B");
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}
