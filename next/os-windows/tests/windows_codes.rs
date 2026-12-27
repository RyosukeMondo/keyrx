//! What Windows makes of single keys, above all with the Japanese layout.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use std::cell::Cell;

use common::{place, Bench};
use keyrx_host::orders::Order;
use keyrx_os_windows::front::ASKS_FOR_RELEASE;
use keyrx_os_windows::gate::Verdict;
use keyrx_os_windows::keys::{Raw, BREAK};
use keyrx_os_windows::machine::Machine as _;

fn event(scan: u32, vk: u32, down: bool) -> Raw {
    Raw {
        scan,
        vk,
        down,
        ..Raw::default()
    }
}

/// What Windows gives for a key, with the codes it says.
fn hook(b: &mut Bench, scan: u32, vk: u32, extended: bool, down: bool) -> Verdict {
    let raw = Raw {
        extended,
        ..event(scan, vk, down)
    };
    let now = b.pc.now();
    let verdict = b.pc.front.see(&raw, || now, || {});
    b.turn();
    verdict
}

/// Windows was not seen to send this pair, but it costs nothing to be ready.
#[test]
fn a_release_with_another_code_than_the_press_counts() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    assert_eq!(hook(&mut b, 0x3A, 0x14, false, true), Verdict::Stop);
    assert_eq!(b.pc.held(), [place("LCtrl")]);
    assert_eq!(hook(&mut b, 0x3A, 0xF0, false, true), Verdict::Stop);
    assert_eq!(b.typed(), "+LCtrl +LCtrl", "a repeat");
    assert_eq!(hook(&mut b, 0x3A, 0xF0, false, false), Verdict::Stop);
    assert!(b.pc.held().is_empty());
}

#[test]
fn caps_lock_can_be_held_on_a_japanese_layout() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    b.pc.japanese();
    b.key("CapsLock", true);
    b.key("C", true);
    b.key("C", false);
    b.key("CapsLock", true);
    b.pass(5_000_000);
    assert_eq!(b.pc.held(), [place("LCtrl")]);
    b.key("CapsLock", false);
    assert_eq!(b.typed(), "+LCtrl +C -C -LCtrl");
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

/// The layout looks again at the release, and Ctrl hides it, whoever holds it.
#[test]
fn caps_lock_ends_beside_ctrl_and_alt_too() {
    for other in ["LCtrl", "RCtrl", "LAlt", "RAlt", "LShift", "LMeta"] {
        for (first, last) in [("CapsLock", other), (other, "CapsLock")] {
            let mut b = Bench::new("CapsLock = \"LCtrl\"");
            b.pc.japanese();
            b.key(first, true);
            b.key(last, true);
            b.key("CapsLock", false);
            b.key(other, false);
            assert!(
                b.pc.held().is_empty(),
                "{first} then {last}: {:?}",
                b.pc.held()
            );
            assert!(b.board.held().is_empty());
        }
    }
}

#[test]
fn where_windows_does_not_answer_caps_lock_is_a_tap() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    hook(&mut b, 0x3A, 0xF0, false, true);
    assert_eq!(b.typed(), "+LCtrl -LCtrl");
}

/// Sending the key makes the layout forget what it promised.
#[test]
fn a_caps_lock_without_a_rule_does_not_stay_down_on_a_japanese_layout() {
    let mut b = Bench::new("A = \"B\"");
    b.pc.japanese();
    for _ in 0..2 {
        b.key("CapsLock", true);
        assert_eq!(b.board.held(), [place("CapsLock")]);
        b.key("CapsLock", true);
        b.key("CapsLock", false);
        assert!(b.board.held().is_empty());
        assert_eq!(b.typed(), "+CapsLock +CapsLock", "as without keyrx");
        assert!(b.pc.held().is_empty() && !b.pc.lamp());
    }
    // Up before the loop got to run.
    b.pc.key(place("CapsLock"), true);
    b.pc.key(place("CapsLock"), false);
    b.turn();
    b.turn();
    assert_eq!(b.typed(), "+CapsLock");
    assert!(b.pc.held().is_empty() && b.board.held().is_empty() && !b.pc.lamp());
}

/// With Shift it is the ordinary key, each time.
#[test]
fn shift_and_caps_lock_change_the_lamp_on_a_japanese_layout() {
    let mut b = Bench::new("A = \"B\"");
    b.pc.japanese();
    b.key("LShift", true);
    for on in [true, false, true] {
        b.key("CapsLock", true);
        b.key("CapsLock", false);
        assert_eq!(b.pc.lamp(), on);
        assert_eq!(b.pc.held(), [place("LShift")]);
    }
    b.key("LShift", false);
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

/// Another key gives `CapsLock` while the real one is held for something else.
#[test]
fn caps_lock_from_a_rule_leaves_the_real_one_alone() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"\nF1 = \"CapsLock\"");
    b.pc.japanese();
    b.key("CapsLock", true);
    b.key("F1", true);
    b.key("F1", false);
    assert_eq!(b.typed(), "+LCtrl +CapsLock");
    b.key("CapsLock", false);
    assert_eq!(b.typed(), "-LCtrl");
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

/// Nothing in the event tells a repeat from a second press: a known limit.
#[test]
fn half_and_full_width_held_down_is_sent_twice_and_not_more() {
    let mut b = Bench::new("A = \"B\"");
    hook(&mut b, 0x29, 0xF3, false, true);
    b.pass(500_000);
    for _ in 0..30 {
        hook(&mut b, 0x29, 0xF4, false, true);
        b.pass(33_000);
    }
    assert_eq!(b.typed(), "+Grave -Grave +Grave -Grave");
}

#[test]
fn ctrl_and_pause_is_break() {
    let mut b = Bench::new("A = \"B\"");
    b.key("LCtrl", true);
    b.typed();
    hook(&mut b, 0x46, 0x03, true, true);
    hook(&mut b, 0x46, 0x03, true, false);
    assert_eq!(b.pc.typed(), [(BREAK, true), (BREAK, false)]);
    let sent = BREAK.send();
    assert_eq!((sent.vk, sent.scan, sent.extended), (3, 0x46, true));
    b.key("LCtrl", false);
    b.typed();
    b.key("Pause", true);
    b.key("Pause", false);
    assert_eq!(b.typed(), "+Pause -Pause");
}

/// Bench with `CapsLock` as Ctrl, held on a Japanese layout.
fn holding() -> Bench {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    b.pc.japanese();
    b.key("CapsLock", true);
    assert_eq!(b.pc.held(), [place("LCtrl")]);
    b
}

#[test]
fn a_held_caps_lock_lasts_until_it_goes_up() {
    let mut b = holding();
    for key in ["C", "D", "E"] {
        b.key(key, true);
        b.key(key, false);
    }
    // No more repeats: another key was the last one.
    b.pass(10_000_000);
    assert_eq!(b.pc.held(), [place("LCtrl")]);
    b.key("CapsLock", false);
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

/// Its release is missed; Ctrl ends when keyrx can see and send again.
#[test]
fn a_missed_release_of_caps_lock_ends_with_the_other_window_or_screen() {
    let mut b = holding();
    b.pc.elevated(true);
    b.turn();
    b.key("CapsLock", false);
    b.pc.elevated(false);
    b.turn();
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
    let mut b = holding();
    b.pc.lock(true);
    b.key("CapsLock", false);
    b.turn();
    b.pc.lock(false);
    b.pass(1_000_000);
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

/// If the layout promises nothing any more, a tap is better than a Ctrl that
/// stays down.
#[test]
fn without_a_promise_a_held_caps_lock_ends() {
    let mut b = holding();
    // The hook gets a Ctrl, and what it asks after that is not answered.
    hook(&mut b, 0x3A, 0xF0, false, false);
    hook(&mut b, 0x1D, 0xA2, false, true);
    hook(&mut b, 0x1D, 0xA2, false, false);
    assert!(b.pc.held().is_empty(), "{:?}", b.pc.held());
}

/// The layout is asked beside an Alt and says that it keeps the release.
#[test]
fn a_promise_that_is_lost_ends_caps_lock_at_once() {
    let mut b = holding();
    let now = b.pc.now();
    let front = &b.pc.front;
    let refused = Raw {
        extra: ASKS_FOR_RELEASE,
        injected: true,
        ..event(0x3A, 0xF0, true)
    };
    let ask = || {
        front.see(&refused, || now, || {});
    };
    front.see(&event(0x38, 0xA4, true), || now, ask);
    b.turn();
    assert_eq!(
        b.pc.held(),
        [place("LAlt")],
        "without the LCtrl of the rule"
    );
}

/// Beside a Ctrl the layout forgets its promise, also when that Ctrl went down
/// before keyrx began.
#[test]
fn beside_a_ctrl_the_layout_is_always_asked() {
    let asked = |b: &Bench| {
        let (now, asked) = (b.pc.now(), Cell::new(false));
        let ordinary = event(0x3A, 0x14, true);
        b.pc.front.see(&ordinary, || now, || asked.set(true));
        asked.get()
    };
    let rules = "CapsLock = \"LShift\"";
    let bench = |japanese| {
        let b = Bench::new(rules);
        b.pc.layout(japanese);
        b.pc.front.layout_is(Some(japanese), b.pc.now());
        b
    };
    assert!(!asked(&bench(true)), "it was promised already");
    let mut b = bench(false);
    b.key("LCtrl", true);
    assert!(!asked(&b), "this layout tells every release");
    let mut b = bench(true);
    b.key("LCtrl", true);
    assert!(asked(&b), "Ctrl went down later");
    let mut b = bench(true);
    b.order(Order::Pause);
    b.key("LCtrl", true);
    b.order(Order::Resume);
    assert!(asked(&b), "Ctrl was down before");
}

#[test]
fn each_of_two_keyboards_ends_its_own_caps_lock() {
    let mut b = holding();
    b.key("CapsLock", true);
    b.key("CapsLock", false);
    b.pass(1_000_000);
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
    b.key("CapsLock", false);
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

/// The layout that promised the release is gone, and the new one says nothing.
#[test]
fn a_held_caps_lock_ends_when_the_layout_changes() {
    for (before, after) in [(false, true), (true, false)] {
        let mut b = Bench::new("CapsLock = \"LCtrl\"");
        b.pc.layout(before);
        b.pass(300_000);
        b.key("CapsLock", true);
        assert_eq!(b.pc.held(), [place("LCtrl")], "{before}");
        b.pc.layout(after);
        b.pass(300_000);
        assert!(b.pc.held().is_empty(), "{before}: {:?}", b.pc.held());
        b.key("CapsLock", false);
        b.pass(300_000);
        assert!(b.pc.held().is_empty() && b.board.held().is_empty());
    }
}

/// Its release takes the promise away from the key that a hand still holds.
#[test]
fn a_release_of_caps_lock_by_another_program_does_not_leave_ctrl_down() {
    let mut b = holding();
    b.pc.foreign(place("CapsLock"), false);
    b.turn();
    b.key("CapsLock", false);
    b.pass(1_000_000);
    assert!(b.pc.held().is_empty(), "{:?}", b.pc.held());
    assert!(b.board.held().is_empty());
}

/// The window in front was read as English, but the layout is Japanese.
#[test]
fn ctrl_beside_caps_lock_does_not_stay_when_the_layout_is_not_known() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    b.pc.front.layout_is(Some(false), 0);
    b.pc.layout(true);
    for (key, down) in [
        ("CapsLock", true),
        ("LCtrl", true),
        ("CapsLock", false),
        ("LCtrl", false),
    ] {
        b.key(key, down);
    }
    assert!(b.board.held().is_empty(), "{:?}", b.board.held());
    assert!(b.pc.held().is_empty(), "{:?}", b.pc.held());
}

/// Its release may be told by nobody, so nothing may wait for it.
#[test]
fn a_caps_lock_that_went_past_does_not_pass_for_ever() {
    for (slow, impatient) in [(true, false), (false, true)] {
        let mut b = Bench::new("CapsLock = \"LCtrl\"");
        b.pc.layout(true);
        b.pass(300_000);
        b.pc.slow(slow);
        b.pc.impatient(impatient);
        b.key("CapsLock", true);
        b.key("CapsLock", false);
        b.pc.slow(false);
        b.pc.impatient(false);
        b.pass(300_000);
        drop(b.pc.typed());
        b.key("CapsLock", true);
        assert_eq!(b.typed(), "+LCtrl", "{slow} {impatient}");
        b.key("CapsLock", false);
        assert_eq!(b.typed(), "-LCtrl", "{slow} {impatient}");
    }
}
