//! When keyrx has to let go of the keys, and that it takes them again.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{place, read, Bench, APPLE, PC, RULES, SPACE};
use keyrx_host::orders::Order;
use keyrx_host::protocol::Mode;

#[test]
fn a_pause_releases_everything_and_the_tap_goes() {
    let mut b = Bench::new(r#"B = "LCtrl""#);
    b.key("B", true);
    assert_eq!(b.board.held(), [place("LCtrl")], "the watchdog can see it");
    b.order(Order::Pause);
    assert_eq!(b.typed(), "+LCtrl -LCtrl");
    assert!(b.mac.is_tapped(), "the release of B is still ours");
    b.key("B", false);
    assert_eq!(b.typed(), "");
    assert!(!b.mac.is_tapped() && b.is_clean());
}

#[test]
fn the_emergency_keys_give_the_plain_keyboard_back() {
    let mut b = Bench::new("LCtrl = \"B\"\nRCtrl = \"C\"\nEscape = \"A\"");
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(name, true);
    }
    assert_eq!(b.typed(), "+B +C -C -B");
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(name, false);
    }
    assert!(b.is_clean() && !b.mac.is_tapped());
    b.key("Escape", true);
    assert_eq!(b.typed(), "+Escape");
}

/// While a password is typed: nothing is changed, seen or kept.
#[test]
fn secure_input_stops_it_and_the_rules_come_back() {
    let mut b = Bench::new("A = \"B\"\nCapsLock = \"LMeta\"");
    b.key("CapsLock", true);
    b.key("A", true);
    b.typed();
    b.mac.view(|view| {
        view.secure_input = true;
        view.secure_by = Some("Login".into());
    });
    b.pass(250_000);
    assert!(
        b.mac.held().is_empty(),
        "nothing stays down in the password"
    );
    b.typed();
    // The hand lets go where keyrx does not see it, and types the password.
    b.key("CapsLock", false);
    b.typed();
    b.tap("A");
    b.pass(3_000_000);
    assert_eq!(b.typed(), "+A -A");
    let notes = b.status().notes.join("\n");
    assert!(notes.contains("Login asks for a password"), "{notes}");
    b.mac.view(|view| view.secure_input = false);
    b.pass(100_000);
    assert!(b.is_clean());
    b.typed();
    b.tap("A");
    assert_eq!(b.typed(), "+B -B");
    assert!(!b.status().notes.join("\n").contains("password"));
}

/// A tap-hold key is undecided when the field for a password opens.
#[test]
fn nothing_is_typed_into_a_password_later() {
    let mut b = Bench::new(SPACE);
    b.key("Space", true);
    b.mac.view(|view| view.secure_input = true);
    b.pass(250_000);
    b.pass(1_000_000);
    let typed = b.typed();
    assert!(!typed.contains("+Space"), "{typed}");
    assert!(b.mac.held().is_empty());
}

#[test]
fn after_the_lock_screen_and_another_user_nothing_stays_down() {
    let hides: [fn(&mut keyrx_os_macos::sight::View, bool); 2] =
        [|view, on| view.locked = on, |view, on| view.away = on];
    for hide in hides {
        let mut b = Bench::new("CapsLock = \"LMeta\"");
        b.key("CapsLock", true);
        b.key("LShift", true);
        b.mac.view(|view| hide(view, true));
        b.pass(250_000);
        b.key("LShift", false);
        b.key("CapsLock", false);
        b.mac.view(|view| hide(view, false));
        b.pass(100_000);
        assert!(b.is_clean());
        b.typed();
        b.tap("CapsLock");
        assert_eq!(b.typed(), "+LMeta -LMeta", "and the rules are back");
    }
}

#[test]
fn after_a_sleep_nothing_stays_down_and_the_rules_are_back() {
    let mut b = Bench::new("CapsLock = \"LMeta\"\nA = \"B\"");
    b.key("CapsLock", true);
    b.key("A", true);
    // The lid closes; both keys go up meanwhile, and nobody says so.
    b.mac.nap(3_600_000_000);
    b.pass(250_000);
    assert!(b.is_clean(), "{:?}", b.mac.held());
    b.typed();
    b.tap("A");
    assert_eq!(b.typed(), "+B -B");
    assert!(b.mac.is_tapped());
}

#[test]
fn a_tap_that_macos_switched_off_is_switched_on_again() {
    let mut b = Bench::new(r#"A = "B""#);
    b.mac.view(|view| view.tap_works = false);
    b.tap("A");
    assert_eq!(b.typed(), "+A -A", "plain, but not dead");
    b.pass(250_000);
    b.tap("A");
    assert_eq!(b.typed(), "+B -B");
    b.mac.front.was_switched_off();
    b.turn();
    let notes = b.status().notes.join("\n");
    assert!(notes.contains("switched the keyboard tap off"), "{notes}");
}

/// The user takes the permission away while keyrx runs: a tap that stays then
/// can stop every key of the computer.
#[test]
fn without_the_permission_the_tap_goes_at_once() {
    let mut b = Bench::new(r#"A = "LShift""#);
    b.key("A", true);
    b.mac.view(|view| view.allowed = false);
    b.pass(250_000);
    assert!(!b.mac.is_tapped());
    assert!(b.mac.held().is_empty());
    assert_eq!(b.mac.mapped(APPLE), 0);
    let status = b.status();
    assert_eq!(status.keyboards_held, 0);
    b.mac.view(|view| view.allowed = true);
    b.pass(2_000_000);
    assert!(b.mac.is_tapped());
    b.key("A", false);
    b.typed();
    b.tap("A");
    assert_eq!(b.typed(), "+LShift -LShift");
}

#[test]
fn without_the_permission_nothing_is_touched() {
    let loaded = read(&format!("{RULES}A = \"B\""));
    let mut b = Bench::with(loaded, |mac| mac.view(|view| view.allowed = false));
    assert!(!b.mac.is_tapped());
    assert_eq!((b.mac.mapped(APPLE), b.mac.mapped(PC)), (0, 0));
    b.tap("A");
    assert_eq!(b.typed(), "+A -A");
}

#[test]
fn it_stands_by_while_another_remapper_runs() {
    let mut b = Bench::new(r#"A = "B""#);
    b.key("A", true);
    b.order(Order::OtherRemappers(vec!["Karabiner-Elements".into()]));
    assert_eq!(b.typed(), "+B -B", "nothing stays down");
    b.key("A", false);
    assert!(!b.mac.is_tapped());
    assert_eq!(b.status().mode, Mode::StandingBy);
    b.order(Order::OtherRemappers(Vec::new()));
    b.tap("A");
    assert_eq!(b.typed(), "+B -B");
}

#[test]
fn a_loop_that_hangs_gives_the_keys_back() {
    let mut b = Bench::new(r#"A = "B""#);
    b.mac.key(APPLE, place("C"), true);
    b.mac.pass(1_100_000);
    b.mac.key(APPLE, place("A"), true);
    assert_eq!(b.typed(), "+A", "the loop has not run");
    b.mac.key(APPLE, place("A"), false);
    b.turn();
    b.typed();
    b.tap("A");
    assert_eq!(b.typed(), "+B -B");
}
