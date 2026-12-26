//! The keyboard goes back to the other programs: no key is lost, and none
//! overtakes another.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::{place, Bench};
use keyrx_engine::Key;
use keyrx_host::orders::Order;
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

/// The hand holds a key, and it repeats in the moment in which the keyboard is
/// given back. The programs had its release already.
#[test]
fn a_repeat_during_a_pause_is_no_new_press() {
    for key in ["RCtrl", "LShift", "C"] {
        let mut b = Bench::new("A = \"B\"");
        b.key(key, true);
        b.pc.key_meanwhile(place(key), true);
        b.order(Order::Pause);
        b.pc.key(place(key), false);
        (0..5).for_each(|_| b.pass(1_000_000));
        assert!(b.pc.held().is_empty(), "{key}: {:?}", b.pc.held());
        assert!(b.board.held().is_empty() && !b.pc.is_hooked(), "{key}");
    }
}

/// While keyrx rests, the hook is off and does not see what the hand does.
#[test]
fn what_was_held_before_a_pause_is_not_believed_after_it() {
    let mut b = Bench::new("A = \"B\"");
    b.order(Order::Pause);
    b.key("A", true);
    b.order(Order::Resume);
    b.order(Order::Pause);
    b.pass(1_000_000);
    assert!(!b.pc.is_hooked());
    b.key("A", false);
    b.order(Order::Resume);
    drop(b.pc.typed());
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B -B");
}

/// Windows had taken Shift away for the number pad when the hook went off.
#[test]
fn a_shift_that_was_due_before_a_pause_is_not_waited_for() {
    let mut b = Bench::new("LShift = \"Numpad4\"");
    b.pc.layout(true);
    b.pc.num_lock_on();
    // Its release is not told, so the hook stays on for a moment.
    b.pc.key(place("CapsLock"), true);
    b.order(Order::Pause);
    b.pc.key(place("LShift"), true);
    b.pc.key(place("Numpad1"), true);
    (0..5).for_each(|_| b.pass(250_000));
    assert!(!b.pc.is_hooked());
    b.pc.key(place("LShift"), false);
    b.pc.key(place("Numpad1"), false);
    b.pc.key(place("CapsLock"), false);
    b.order(Order::Resume);
    for (key, down) in [
        ("LShift", true),
        ("C", true),
        ("C", false),
        ("LShift", false),
    ] {
        b.key(key, down);
    }
    let mut held = b.pc.held();
    held.retain(|key| *key != place("CapsLock"));
    assert!(held.is_empty(), "{held:?}");
}
