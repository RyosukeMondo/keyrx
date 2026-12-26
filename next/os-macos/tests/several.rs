//! Two keyboards, two keyrx, and moments when nobody looks: what a review by
//! others found in the first version.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;

use common::{place, Bench, APPLE, PC};
use keyrx_host::orders::Order;
use keyrx_os_macos::board::Board;
use keyrx_os_macos::front::Front;
use keyrx_os_macos::os::MacOs;

#[test]
fn the_same_modifier_on_two_keyboards_comes_up_with_the_last() {
    for (first, second) in [(APPLE, PC), (PC, APPLE)] {
        let mut b = Bench::new("");
        b.key_on(APPLE, "LShift", true);
        b.key_on(PC, "LShift", true);
        b.key_on(first, "LShift", false);
        assert!(
            b.mac.held().contains(&place("LShift")),
            "one still holds it"
        );
        b.key_on(second, "LShift", false);
        b.pass(3_000_000);
        assert!(b.is_clean(), "{:?}", b.mac.held());
    }
}

#[test]
fn a_modifier_comes_up_although_the_other_keyboard_said_nothing() {
    let mut b = Bench::new("LShift = \"LCtrl\"");
    b.key_on(APPLE, "LShift", true);
    b.key_on(PC, "LShift", true);
    // macOS may be silent as long as the flags stay the same.
    b.mac.hand_goes_silently(APPLE, place("LShift"));
    b.key_on(PC, "LShift", false);
    assert!(b.is_clean(), "{:?}", b.mac.held());
}

#[test]
fn a_key_pressed_before_its_keyboard_is_known_comes_up() {
    let mut b = Bench::new("B = \"C\"");
    for name in ["A", "B", "LShift"] {
        b.mac.plug(77, "Keyboard by Bluetooth", false);
        b.mac.key(77, place(name), true);
        b.turn();
        b.pass(600_000);
        b.key_on(77, name, false);
        b.typed();
        b.pass(3_000_000);
        assert_eq!(b.typed(), "", "nothing repeats");
        assert!(b.is_clean(), "{name}: {:?}", b.mac.held());
        b.mac.unplug(77);
        b.turn();
    }
}

#[test]
fn borrowed_keys_are_their_own_while_keys_are_hidden() {
    let mut b = Bench::new("CapsLock = \"Escape\"");
    b.mac.view(|view| view.secure_input = true);
    b.pass(300_000);
    assert_eq!((b.mac.mapped(APPLE), b.mac.mapped(PC)), (0, 0));
    b.tap("CapsLock");
    assert_eq!(b.typed(), "+CapsLock");
    b.mac.view(|view| view.secure_input = false);
    b.pass(300_000);
    assert_eq!((b.mac.mapped(APPLE), b.mac.mapped(PC)), (1, 4));
    b.tap("CapsLock");
    assert_eq!(b.typed(), "+Escape -Escape");
}

#[test]
fn a_keyboard_that_goes_while_keys_are_hidden_is_gone_afterwards() {
    let mut b = Bench::new("A = \"LShift\"");
    b.key_on(PC, "A", true);
    b.mac.unplug(PC);
    b.mac.view(|view| view.locked = true);
    b.pass(300_000);
    b.mac.view(|view| view.locked = false);
    b.pass(300_000);
    let names: Vec<_> = b.status().keyboards.into_iter().map(|k| k.name).collect();
    assert_eq!(names, ["Magic Keyboard", "All other keyboards"]);
    assert!(b.is_clean());
}

#[test]
fn a_second_keyrx_leaves_alone_what_the_first_one_borrowed() {
    let mut b = Bench::new("CapsLock = \"Escape\"");
    b.mac.another_keyrx(true);
    let board: &'static Board = Box::leak(Box::default());
    drop(MacOs::new(b.mac.clone(), Arc::new(Front::default()), board));
    b.tap("CapsLock");
    assert_eq!(b.typed(), "+Escape -Escape");
}

#[test]
fn what_is_released_while_keyrx_is_paused_changes_no_later_key() {
    let mut b = Bench::new("");
    b.order(Order::Pause);
    b.mac.key(APPLE, place("LShift"), true);
    b.turn();
    b.order(Order::Resume);
    b.order(Order::Pause);
    b.key("LShift", false);
    b.order(Order::Resume);
    b.typed();
    b.tap("A");
    let flags: Vec<_> = b.mac.typed().iter().map(|typed| typed.flags).collect();
    assert_eq!(flags, [0, 0]);
}

#[test]
fn a_loop_that_hangs_releases_all_and_its_rules_come_back() {
    let mut b = Bench::new("C = \"D\"");
    b.key("A", true);
    b.key("LShift", true);
    // The loop does not turn meanwhile.
    b.mac.key(APPLE, place("B"), true);
    b.mac.pass(1_500_000);
    b.mac.key(APPLE, place("B"), false);
    b.mac.key(APPLE, place("A"), false);
    b.mac.key(APPLE, place("LShift"), false);
    b.turn();
    b.typed();
    b.pass(2_000_000);
    assert_eq!(b.typed(), "", "nothing repeats");
    assert!(b.is_clean(), "{:?}", b.mac.held());
    b.tap("C");
    assert_eq!(b.typed(), "+D -D");
}

#[test]
fn a_keyboard_without_rules_keeps_its_caps_lock() {
    let text =
        "version = 1\n[[keyboard]]\nmatch = \"USB*\"\n[keyboard.keys]\nCapsLock = \"Escape\"\n";
    let mut b = Bench::with_text(text);
    b.tap("CapsLock");
    assert_eq!(b.typed(), "+CapsLock");
    b.key_on(PC, "CapsLock", true);
    b.key_on(PC, "CapsLock", false);
    assert_eq!(b.typed(), "+Escape -Escape");
}

#[test]
fn a_keyboard_that_goes_with_its_first_key_down_leaves_nothing() {
    let mut b = Bench::new("");
    b.mac.plug(77, "Keyboard by Bluetooth", false);
    b.mac.key(77, place("A"), true);
    b.turn();
    b.mac.unplug(77);
    b.turn();
    b.typed();
    b.pass(2_000_000);
    assert_eq!(b.typed(), "");
    assert!(b.is_clean(), "{:?}", b.mac.held());
}

#[test]
fn it_says_when_keys_do_not_name_their_keyboard() {
    let mut b = Bench::new("");
    b.tap("A");
    assert!(b.status().notes.is_empty());
    b.mac.nameless();
    b.tap("A");
    let notes = b.status().notes.join(" ");
    assert!(notes.contains("did not say which keyboard"), "{notes}");
}
