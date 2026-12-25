//! The whole service on a pretend Windows: what the programs get.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{place, Bench, SPACE};
use keyrx_host::orders::Order;
use keyrx_host::protocol::Mode;
use keyrx_os_windows::gate::Verdict;
use keyrx_os_windows::keys::{Place, Raw, BREAK};
use keyrx_os_windows::machine::{Machine as _, Press};

#[test]
fn rules_apply_and_the_original_key_is_not_seen() {
    let mut b = Bench::new(r#"A = "B""#);
    for name in ["A", "C"] {
        b.key(name, true);
        b.key(name, false);
    }
    assert_eq!(b.typed(), "+B -B +C -C");
}

#[test]
fn it_repeats_what_was_sent_not_what_was_pressed() {
    let mut b = Bench::new(r#"A = "B""#);
    b.key("A", true);
    b.pass(500_000);
    b.key("A", true);
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B +B +B -B");
}

/// Everything happened before the loop got to run.
#[test]
fn a_late_loop_keeps_the_order() {
    let mut b = Bench::new(r#"A = "B""#);
    for (name, down) in [("C", true), ("C", true), ("A", true), ("A", true)] {
        b.pc.key(place(name), down);
    }
    b.pc.key(place("C"), false);
    b.turn();
    b.turn();
    assert_eq!(b.typed(), "+C +C +B +B -C");
}

#[test]
fn a_tap_hold_key_works_by_when_keys_were_pressed() {
    let mut b = Bench::new(SPACE);
    b.key("Space", true);
    b.pc.pass(150_000);
    b.pc.key(place("Space"), false);
    b.pass(100_000);
    assert_eq!(b.typed(), "+Space -Space");
    b.key("Space", true);
    b.pass(200_000);
    b.key("C", true);
    assert_eq!(b.typed(), "+LCtrl +C");
}

#[test]
fn a_key_pressed_before_the_start_gets_its_release() {
    let mut b = Bench::new(r#"LShift = "X""#);
    b.order(Order::Pause);
    assert!(!b.pc.is_hooked(), "no hook while it is not needed");
    b.key("LShift", true);
    b.order(Order::Resume);
    assert!(b.pc.is_hooked());
    b.key("LShift", false);
    assert_eq!(b.typed(), "+LShift -LShift");
    b.key("LShift", true);
    assert_eq!(b.typed(), "+X");
}

#[test]
fn a_pause_releases_everything_and_the_hook_goes() {
    let mut b = Bench::new(r#"CapsLock = "LCtrl""#);
    b.key("CapsLock", true);
    assert_eq!(b.board.held(), [place("LCtrl")], "the watchdog can see it");
    b.order(Order::Pause);
    assert_eq!(b.typed(), "+LCtrl -LCtrl");
    assert!(b.pc.is_hooked(), "the release of CapsLock is still ours");
    b.key("CapsLock", false);
    assert_eq!(b.typed(), "");
    assert!(!b.pc.is_hooked());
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
    assert!(b.pc.held().is_empty() && !b.pc.is_hooked());
    b.key("Escape", true);
    assert_eq!(b.typed(), "+Escape");
}

#[test]
fn after_the_lock_screen_nothing_stays_down() {
    let mut b = Bench::new("CapsLock = \"LMeta\"");
    b.key("CapsLock", true);
    b.key("LShift", true);
    b.pc.lock(true);
    b.turn();
    assert_eq!(b.pc.held(), [place("LMeta"), place("LShift")]);
    // The hand lets go where nobody sees it.
    b.pc.lock(false);
    b.turn();
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
    b.typed();
    b.key("CapsLock", true);
    b.key("CapsLock", false);
    assert_eq!(b.typed(), "+LMeta -LMeta", "and the rules are back");
}

#[test]
fn after_a_window_of_an_administrator_nothing_stays_down() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    b.key("CapsLock", true);
    b.pc.elevated(true);
    b.turn();
    assert_eq!(b.pc.held(), [place("LCtrl")], "Windows dropped the release");
    b.key("X", true);
    b.key("X", false);
    b.pc.elevated(false);
    b.turn();
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

#[test]
fn altgr_works_with_and_without_a_rule() {
    let mut b = Bench::new(r#"B = "RAlt""#);
    b.key("RAlt", true);
    b.key("RAlt", false);
    assert_eq!(b.typed(), "+LCtrl +RAlt -LCtrl -RAlt", "one Ctrl, not two");
    b.key("B", true);
    b.key("B", false);
    assert_eq!(b.typed(), "+LCtrl +RAlt -LCtrl -RAlt");
    assert!(b.pc.held().is_empty());
    let mut b = Bench::new(r#"RAlt = "B""#);
    b.key("RAlt", true);
    b.key("RAlt", false);
    assert_eq!(b.typed(), "+B -B", "the made-up Ctrl is gone");
}

#[test]
fn rules_for_one_keyboard_are_off_and_the_others_work() {
    let one = "[[keyboard]]\nmatch = \"Keypad*\"\n[keyboard.keys]\nA = \"C\"\n";
    let all = "[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nB = \"D\"\n";
    let mut b = Bench::with_text(&format!("version = 1\n{one}{all}"));
    for name in ["A", "B"] {
        b.key(name, true);
        b.key(name, false);
    }
    assert_eq!(b.typed(), "+A -A +D -D");
    let status = b.status();
    let off = &status.rules_off[0];
    assert_eq!((off.pattern.as_str(), off.rules), ("Keypad*", 1));
    assert_eq!(off.places[0].line, 5);
    assert!(off.because.contains("driver"), "{}", off.because);
    let said = status.notes.iter().any(|n| n.contains("line 5"));
    assert!(said, "{:?}", status.notes);
    let mut b = Bench::with_text(&format!("version = 1\n{one}"));
    assert!(!b.pc.is_hooked(), "nothing to do, so nothing is taken");
    b.key("A", true);
    assert_eq!(b.typed(), "+A");
}

#[test]
fn keys_without_a_name_pass_as_they_are() {
    let mut b = Bench::new(r#"A = "B""#);
    let unnamed = Place(0xE06D);
    for down in [true, true, false] {
        b.pc.key(unnamed, down);
        b.turn();
    }
    let expected = [(unnamed, true), (unnamed, true), (unnamed, false)];
    assert_eq!(b.pc.typed(), expected);
}

#[test]
fn a_hook_that_windows_removed_is_set_again() {
    let mut b = Bench::new(r#"A = "B""#);
    b.pc.lose_the_hook();
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+A -A", "plain, but not dead");
    for _ in 0..8 {
        b.pass(500_000);
    }
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B -B");
}

#[test]
fn it_says_that_it_does_not_see_the_keys_of_an_administrator() {
    let mut b = Bench::new(r#"A = "B""#);
    let says = |b: &mut Bench| b.status().notes.iter().any(|n| n.contains("administrator"));
    assert!(!says(&mut b));
    b.pc.elevated(true);
    b.turn();
    assert!(says(&mut b));
    b.pc.elevated(false);
    b.turn();
    assert!(!says(&mut b));
}

#[test]
fn it_stands_by_while_another_remapper_runs() {
    let mut b = Bench::new(r#"A = "B""#);
    b.key("A", true);
    b.order(Order::OtherRemappers(vec!["yamy".into()]));
    assert_eq!(b.typed(), "+B -B", "nothing stays down");
    b.key("A", false);
    assert!(!b.pc.is_hooked());
    let status = b.status();
    assert_eq!(status.mode, Mode::StandingBy);
    assert_eq!(status.other_remappers, ["yamy"]);
    assert!(status.notes.iter().any(|n| n.contains("yamy")));
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+A -A");
    // "Use it anyway" counts for this one, not for the next.
    b.order(Order::Resume);
    assert_eq!(b.status().mode, Mode::Remapping);
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B -B");
    b.order(Order::OtherRemappers(vec!["kanata".into(), "yamy".into()]));
    assert_eq!(b.status().mode, Mode::StandingBy);
    b.order(Order::OtherRemappers(Vec::new()));
    assert_eq!(b.status().mode, Mode::Remapping);
}

/// What Windows gives for a key, with the codes it says.
fn hook(b: &mut Bench, scan: u32, vk: u32, extended: bool, down: bool) -> Verdict {
    let raw = Raw {
        scan,
        vk,
        extended,
        down,
        ..Raw::default()
    };
    let now = b.pc.now();
    let verdict = b.pc.front.see(&raw, || now);
    b.turn();
    verdict
}

/// Windows takes no release there, and nothing can change that without the
/// rights of an administrator. So the user has to be told what helps.
#[test]
fn a_modifier_stuck_in_a_window_of_an_administrator_is_said_and_the_real_key_helps() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    b.key("CapsLock", true);
    b.pc.elevated(true);
    b.turn();
    b.key("CapsLock", false);
    b.pass(20_000_000);
    assert_eq!(b.pc.held(), [place("LCtrl")], "Windows holds it");
    let status = b.status();
    assert_eq!(status.stuck_keys, ["LCtrl"]);
    let notes = status.notes.join("\n");
    let help = "press and release the real left Ctrl once";
    assert!(notes.contains(help), "{notes}");
    b.key("LCtrl", true);
    b.key("LCtrl", false);
    assert!(b.pc.held().is_empty(), "the real key ends it");
    b.pc.elevated(false);
    b.turn();
    let status = b.status();
    assert!(status.stuck_keys.is_empty() && !status.notes.join("\n").contains("left Ctrl"));
}

#[test]
fn a_window_of_an_administrator_is_noticed_without_news_from_windows() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    b.key("CapsLock", true);
    b.pc.elevated_silently(true);
    b.pass(250_000);
    assert!(b.status().notes.iter().any(|n| n.contains("administrator")));
    b.key("CapsLock", false);
    b.pc.elevated_silently(false);
    b.pass(250_000);
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

#[test]
fn win_is_up_before_win_l_locks_the_screen() {
    let mut b = Bench::new("LAlt = \"LMeta\"\nLMeta = \"LAlt\"");
    b.key("LAlt", true);
    b.key("L", true);
    assert_eq!(b.typed(), "+LMeta +L -L -LMeta");
    b.pc.lock(true);
    b.turn();
    b.key("L", false);
    b.key("LAlt", false);
    b.pass(1_000_000);
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

#[test]
fn win_l_that_does_not_lock_leaves_win_usable() {
    let mut b = Bench::new("CapsLock = \"LMeta\"");
    b.key("CapsLock", true);
    b.key("L", true);
    b.key("L", true);
    b.key("L", false);
    b.typed();
    b.key("E", true);
    b.key("E", false);
    b.key("CapsLock", false);
    assert_eq!(b.typed(), "+LMeta +E -E -LMeta");
    b.key("CapsLock", true);
    b.key("L", true);
    b.key("CapsLock", false);
    b.key("L", false);
    assert_eq!(b.typed(), "+LMeta +L -L -LMeta");
    b.key("L", true);
    b.key("L", false);
    assert_eq!(b.typed(), "+L -L", "alone it is a letter");
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

/// Shift+CapsLock on a Japanese layout. Whether Windows sends this pair is not
/// known yet (`vm-tests`).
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
fn shift_goes_up_around_a_key_of_the_number_pad() {
    let mut b = Bench::new("A = \"B\"");
    b.key("LShift", true);
    let lift = |b: &mut Bench, down| hook(b, 0x22A, 0xA0, false, down);
    assert_eq!(lift(&mut b, false), Verdict::Stop, "for the real key");
    assert_eq!(lift(&mut b, true), Verdict::Stop);
    let four = [Press {
        place: place("Numpad4"),
        down: true,
    }];
    let front = std::sync::Arc::clone(&b.pc.front);
    let passed = front.while_sending(&four, || lift(&mut b, false));
    assert_eq!(passed, Verdict::Pass, "for the one that is sent");
    assert_eq!(lift(&mut b, true), Verdict::Pass, "and it comes back");
    assert_eq!(lift(&mut b, false), Verdict::Stop);
    // It is no reason to let the Ctrl of AltGr pass.
    let ctrl = front.while_sending(&four, || hook(&mut b, 0x21D, 0xA2, false, true));
    assert_eq!(ctrl, Verdict::Stop);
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
