//! The whole service on a pretend Mac: what the programs get.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{place, read, Bench, APPLE, PC, RULES, SPACE};
use keyrx_host::orders::Order;
use keyrx_host::protocol::Mode;
use keyrx_os_macos::keys::{Place, FN, FN_IS_DOWN};

const SHIFT: u64 = 0x2_0000;
const CONTROL: u64 = 0x4_0000;
const COMMAND: u64 = 0x10_0000;

fn flags(b: &Bench) -> Vec<u64> {
    b.mac.typed().iter().map(|typed| typed.flags).collect()
}

#[test]
fn rules_apply_and_the_original_key_is_not_seen() {
    let mut b = Bench::new(r#"A = "B""#);
    b.tap("A");
    b.tap("C");
    assert_eq!(b.typed(), "+B -B +C -C");
}

#[test]
fn a_tap_hold_key_works_by_when_keys_were_pressed() {
    let mut b = Bench::new(SPACE);
    b.key("Space", true);
    b.mac.pass(150_000);
    b.mac.key(APPLE, place("Space"), false);
    b.pass(100_000);
    assert_eq!(b.typed(), "+Space -Space");
    b.key("Space", true);
    b.pass(200_000);
    b.key("C", true);
    assert_eq!(b.typed(), "+LCtrl +C");
}

/// Programs look at the flags of an event, not at the presses before.
#[test]
fn a_modifier_made_by_a_rule_is_in_the_flags_of_keys_and_clicks() {
    let mut b = Bench::new("CapsLock = \"LMeta\"\nLShift = \"X\"");
    b.key("CapsLock", true);
    b.key("C", true);
    assert_eq!(flags(&b), [COMMAND | 0x8, COMMAND | 0x8]);
    assert_eq!(b.mac.click(), COMMAND | 0x8);
    b.key("C", false);
    b.key("CapsLock", false);
    assert_eq!(flags(&b), [COMMAND | 0x8, 0]);
    // A real Shift with another meaning is none.
    b.key("LShift", true);
    assert_eq!((flags(&b), b.mac.click()), (vec![0], 0));
}

#[test]
fn left_and_right_modifiers_are_told_apart() {
    let mut b = Bench::new("LShift = \"RMeta\"\nRCtrl = \"RCtrl\"");
    b.key("RShift", true);
    b.key("A", true);
    assert_eq!(flags(&b), [SHIFT | 0x4, SHIFT | 0x4]);
    b.key("LShift", true);
    let both = SHIFT | 0x4 | COMMAND | 0x10;
    assert_eq!(b.typed(), "+RMeta");
    b.key("RShift", false);
    b.key("LShift", false);
    assert_eq!(flags(&b), [both & !(SHIFT | 0x4), 0]);
    for name in ["LCtrl", "RCtrl", "LAlt", "RAlt", "LMeta", "RMeta"] {
        b.tap(name);
        assert_eq!(b.typed(), format!("+{name} -{name}"));
    }
}

#[test]
fn it_repeats_what_was_sent_not_what_was_pressed() {
    let mut b = Bench::new("A = \"B\"\nLShift = \"X\"\nC = \"LCtrl\"");
    b.key("A", true);
    b.mac.repeat(APPLE, place("A"));
    b.pass(499_000);
    assert_eq!(b.typed(), "+B", "the delay that the user has set");
    b.pass(1_000);
    b.pass(83_333);
    b.key("RShift", true);
    b.pass(83_333);
    assert_eq!(b.typed(), "~B ~B +RShift ~B");
    b.key("A", false);
    b.key("RShift", false);
    b.pass(2_000_000);
    assert_eq!(b.typed(), "-B -RShift");
    // A modifier becomes a letter, and the other way round.
    b.key("LShift", true);
    b.pass(500_000);
    b.key("LShift", false);
    b.key("C", true);
    b.pass(5_000_000);
    b.key("C", false);
    assert_eq!(b.typed(), "+X ~X -X +LCtrl -LCtrl");
}

#[test]
fn a_computer_that_was_busy_does_not_catch_up_with_repeats() {
    let mut b = Bench::new(r#"A = "B""#);
    b.key("A", true);
    b.pass(3_000_000);
    assert_eq!(b.typed(), "+B ~B");
}

/// かな, 英数 and the keys for signs of an Apple keyboard.
#[test]
fn a_japanese_apple_keyboard() {
    let mut b = Bench::new("");
    for (code, name) in [
        (0x68, "Hangeul"),
        (0x66, "Hanja"),
        (0x5D, "Yen"),
        (0x5E, "Ro"),
        (0x5F, "?"),
    ] {
        b.mac.key(APPLE, Place(code), true);
        b.mac.key(APPLE, Place(code), false);
        b.turn();
        assert_eq!(b.typed(), format!("+{name} -{name}"));
    }
    let mut b = Bench::new("Hanja = { tap = \"Hanja\", hold = \"LMeta\", after = 200 }\nRMeta = \"Hangeul\"\nYen = \"Backslash\"");
    b.tap("Hanja");
    b.tap("RMeta");
    b.tap("Yen");
    let expected = "+Hanja -Hanja +Hangeul -Hangeul +Backslash -Backslash";
    assert_eq!(b.typed(), expected);
    b.key("Hanja", true);
    b.pass(200_000);
    b.key("Q", true);
    assert_eq!(b.typed(), "+LMeta +Q");
}

/// macOS throws these keys away. With keyrx they work.
#[test]
fn a_japanese_pc_keyboard() {
    let rules = "Henkan = \"Hangeul\"\nMuhenkan = { tap = \"Hanja\", hold = \"LCtrl\", after = 200 }\nKatakanaHiragana = \"RMeta\"";
    let mut b = Bench::new(rules);
    for name in ["Henkan", "Muhenkan", "KatakanaHiragana"] {
        b.key_on(PC, name, true);
        b.key_on(PC, name, false);
    }
    let expected = "+Hangeul -Hangeul +Hanja -Hanja +RMeta -RMeta";
    assert_eq!(b.typed(), expected);
    b.order(Order::Pause);
    assert_eq!(b.mac.mapped(PC), 0, "it has its own codes again");
    b.key_on(PC, "Henkan", true);
    assert_eq!(b.typed(), "");
}

/// F13 to F15 have the codes of these three.
#[test]
fn print_screen_of_a_pc_keyboard_is_not_f13() {
    let mut b = Bench::new("PrintScreen = \"A\"\nF13 = \"B\"");
    b.key_on(PC, "PrintScreen", true);
    b.key_on(PC, "PrintScreen", false);
    b.tap("F13");
    assert_eq!(b.typed(), "+A -A +B -B");
}

#[test]
fn caps_lock_is_a_key_like_any_other_and_the_lamp_stays() {
    let mut b = Bench::new(r#"CapsLock = { tap = "Escape", hold = "LCtrl", after = 200 }"#);
    b.tap("CapsLock");
    b.key("CapsLock", true);
    b.pass(200_000);
    b.key("CapsLock", false);
    b.tap("A");
    assert_eq!(b.typed(), "+Escape -Escape +LCtrl -LCtrl +A -A");
    b.order(Order::Pause);
    assert_eq!(b.mac.mapped(APPLE), 0);
}

#[test]
fn a_caps_lock_that_a_rule_makes_switches_the_lamp() {
    const LAMP: u64 = 0x1_0000;
    let mut b = Bench::new(r#"F13 = "CapsLock""#);
    b.tap("A");
    b.tap("F13");
    b.tap("A");
    // Without a rule it does what it always does, too.
    b.tap("CapsLock");
    b.tap("A");
    assert_eq!(flags(&b), [0, 0, LAMP, LAMP, LAMP, 0, 0, 0]);
    b.pass(5_000_000);
    assert!(b.typed().is_empty() && b.is_clean());
}

/// fn is not a key for keyrx, but Fn+Q has to stay Fn+Q.
#[test]
fn the_fn_key_passes_and_counts() {
    let mut b = Bench::new(r#"A = "B""#);
    b.mac.key(APPLE, FN, true);
    b.tap("A");
    assert_eq!(flags(&b), [FN_IS_DOWN; 3]);
    b.mac.key(APPLE, FN, false);
    b.tap("A");
    assert_eq!(flags(&b), [0; 3]);
}

#[test]
fn media_keys_can_have_rules_and_those_without_a_name_pass() {
    let mut b = Bench::new("Mute = \"F5\"\nF6 = \"MediaPlayPause\"");
    b.tap("Mute");
    b.tap("F6");
    let expected = "+F5 -F5 +MediaPlayPause -MediaPlayPause";
    assert_eq!(b.typed(), expected);
    let brightness = Place(0x102);
    b.mac.key(APPLE, brightness, true);
    b.mac.key(APPLE, brightness, false);
    let typed = b.mac.typed();
    assert_eq!((typed.len(), typed[0].place), (2, brightness));
}

#[test]
fn rules_for_one_keyboard() {
    let one = "[[keyboard]]\nmatch = \"USB*\"\n[keyboard.keys]\nA = \"C\"\n";
    let all = "[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nA = \"D\"\n";
    let text = format!("version = 1\n{one}{all}");
    let mut b = Bench::with_text(&text);
    b.key_on(PC, "A", true);
    b.key_on(APPLE, "A", true);
    b.key_on(PC, "A", false);
    b.key_on(APPLE, "A", false);
    assert_eq!(b.typed(), "+C +D -C -D");
    assert!(b.status().rules_off.is_empty());
    // If macOS does not say from where a key comes, that is said and only
    // rules for all keyboards apply.
    b.mac.nameless();
    b.key_on(PC, "A", true);
    b.key_on(PC, "A", false);
    assert_eq!(b.typed(), "+D -D");
    b.mac.front.plugged();
    b.turn();
    let off = &b.status().rules_off;
    assert_eq!(off.len(), 1);
    assert!(
        off[0].because.contains("which keyboard"),
        "{}",
        off[0].because
    );
}

#[test]
fn a_keyboard_that_is_pulled_out_leaves_nothing_down() {
    let mut b = Bench::new(r#"A = "LShift""#);
    b.key_on(PC, "A", true);
    b.key_on(APPLE, "B", true);
    b.mac.unplug(PC);
    b.turn();
    assert_eq!(b.typed(), "+LShift +B -LShift");
    b.mac.plug(PC, "USB Keyboard", true);
    b.turn();
    assert_eq!(b.mac.mapped(PC), 4);
    b.key_on(PC, "Henkan", true);
    b.key_on(APPLE, "B", false);
    assert_eq!(b.typed(), "-B");
}

#[test]
fn a_key_pressed_before_the_start_gets_its_release() {
    let mut b = Bench::new(r#"LShift = "X""#);
    b.order(Order::Pause);
    assert!(!b.mac.is_tapped(), "no tap while it is not needed");
    b.key("LShift", true);
    b.order(Order::Resume);
    assert!(b.mac.is_tapped());
    b.key("A", true);
    let typed = b.mac.typed();
    assert_eq!(typed[1].flags, SHIFT | 0x2, "that Shift is still down");
    b.key("LShift", false);
    b.key("LShift", true);
    assert_eq!(b.typed(), "-LShift +X");
}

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

#[test]
fn control_and_command_are_what_they_say() {
    let mut b = Bench::new("LCtrl = \"LMeta\"\nLMeta = \"LCtrl\"");
    b.key("LCtrl", true);
    b.tap("C");
    b.key("LCtrl", false);
    b.key("LMeta", true);
    b.tap("C");
    b.key("LMeta", false);
    let (command, control) = (COMMAND | 0x8, CONTROL | 0x1);
    let expected = [command, command, command, 0, control, control, control, 0];
    assert_eq!(flags(&b), expected);
}
