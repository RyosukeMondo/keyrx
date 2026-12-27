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
    b.pc.num_lock_on();
    // The hook stays on for it, until another layout ends it: no key moves then.
    b.pc.key(place("CapsLock"), true);
    b.order(Order::Pause);
    b.pc.key(place("LShift"), true);
    b.pc.key(place("Numpad1"), true);
    b.pc.layout(true);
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

/// Seen in Windows 11 (`vm-tests/30-skipped.sh`): the hook of another program is
/// slow, so Windows gives the key to the programs and tells keyrx afterwards, or
/// never.
#[test]
fn a_key_that_went_past_a_slow_hook_is_not_typed_again() {
    let mut b = Bench::new("A = \"B\"\nC = \"LCtrl\"");
    b.pc.slow(true);
    for _ in 0..2 {
        for key in ["B", "C", "A"] {
            b.key(key, true);
            b.key(key, false);
        }
        assert_eq!(b.typed(), "+B -B +C -C +A -A");
        b.key("LShift", true); // so that other releases are lost
        b.key("LShift", true);
        b.key("LShift", false);
        drop(b.pc.typed());
    }
    b.pc.slow(false);
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

/// The same while the key was held already.
#[test]
fn a_repeat_that_went_past_ends_what_the_rule_holds() {
    let mut b = Bench::new("C = \"LCtrl\"");
    b.key("C", true);
    assert_eq!(b.typed(), "+LCtrl");
    b.pc.slow(true);
    b.key("C", true);
    b.pc.slow(false);
    b.key("C", false);
    assert!(b.pc.held().is_empty(), "{:?}", b.pc.held());
    assert!(b.board.held().is_empty());
}

/// The programs have the press, so they need the release, too, although Windows
/// waits for the hook again.
#[test]
fn a_press_that_went_past_gets_its_release() {
    let mut b = Bench::new("A = \"B\"");
    b.pc.slow(true);
    b.key("A", true);
    b.pc.slow(false);
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+A +A -A");
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B -B");
}

/// The hook got the press, but the release went past it and nobody told. Raw Input
/// did, and that is enough: no other key has to be pressed.
#[test]
fn a_release_that_went_past_ends_what_the_rule_holds() {
    for behind in [0, 1] {
        let mut b = Bench::new("C = \"LCtrl\"");
        b.pc.tells_after(behind);
        b.pc.key(place("LShift"), true); // so that the release of C is lost
        b.key("C", true);
        b.pc.slow(true);
        b.key("C", false);
        b.pc.slow(false);
        b.pc.tells_after(0);
        b.turn();
        assert_eq!(b.pc.held(), [place("LShift")]);
        assert!(b.board.held() == [place("LShift")], "{:?}", b.board.held());
        drop(b.pc.typed());
        b.key("C", true);
        b.key("C", false);
        assert_eq!(b.typed(), "+LCtrl -LCtrl");
    }
}

/// `LowLevelHooksTimeout` is shorter than keyrx believes. Only Raw Input knows then
/// that the programs have the key.
#[test]
fn a_key_past_an_impatient_windows_stays_with_the_programs() {
    let mut b = Bench::new("A = \"B\"\nC = \"LCtrl\"");
    b.pc.impatient(true);
    for key in ["A", "C", "A", "C"] {
        b.key(key, true);
        b.key(key, true);
        b.key(key, false);
        b.turn();
        assert!(b.pc.held().is_empty(), "{key}: {:?}", b.pc.held());
    }
    assert_eq!(b.typed(), "+A +A -A +C +C -C +A +A -A +C +C -C");
    b.pc.impatient(false);
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B -B");
}

/// Raw Input is behind: a release of the stroke before must not end this one.
#[test]
fn an_old_release_does_not_end_a_new_press() {
    let mut b = Bench::new("C = \"LCtrl\"");
    b.pc.tells_after(1);
    b.pc.slow(true);
    b.key("C", true);
    b.key("C", false);
    b.pc.slow(false);
    drop(b.pc.typed());
    b.key("C", true);
    b.pc.tells_after(0);
    b.turn();
    assert_eq!(b.typed(), "+LCtrl");
    b.key("C", false);
    assert_eq!(b.typed(), "-LCtrl");
}

/// Shift was pressed for keyrx, and a pause leaves it to the hook until it is up.
/// The one that Windows makes up after the number pad went past, so its release is
/// for the programs.
#[test]
fn a_shift_of_windows_that_went_past_gets_its_release() {
    let mut b = Bench::new("LShift = \"LCtrl\"");
    b.pc.num_lock_on();
    b.key("LShift", true);
    b.order(Order::Pause);
    b.key("Numpad4", true);
    b.pc.slow(true);
    b.key("C", true);
    b.key("C", false);
    b.pc.slow(false);
    assert!(b.pc.held().contains(&place("LShift")));
    b.key("LShift", false);
    b.key("Numpad4", false);
    assert!(b.pc.held().is_empty(), "{:?}", b.pc.held());
}

/// The same for one that comes back after a key that keyrx sent, and so says that
/// a program sent it, too (found by `random_desk.rs`).
#[test]
fn a_shift_that_comes_back_past_a_slow_hook_gets_its_release() {
    let space = r#"Space = { tap = "Space", hold = "LShift", after = 200 }"#;
    let mut b = Bench::new(space);
    b.pc.num_lock_on();
    b.pc.key(place("Numpad4"), true);
    b.pc.key(place("Space"), true);
    b.turn();
    b.pc.key(place("RShift"), true);
    b.pc.slow(true);
    b.order(Order::Pause);
    b.pc.slow(false);
    b.key("RShift", false);
    b.order(Order::Resume);
    b.key("Space", false);
    b.key("Numpad4", false);
    b.pass(100_000);
    assert!(b.pc.held().is_empty(), "{:?}", b.pc.held());
}
