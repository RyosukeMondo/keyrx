//! Holds that do not disturb typing: `typing = "other_hand"` and `pause`.

mod common;

use common::keyboard;

/// Home row: A is Shift, S is Ctrl on the left, J is Ctrl on the right.
const HOME: &str = "A = { tap = \"A\", hold = \"LShift\", typing = \"other_hand\" }\n\
    S = { tap = \"S\", hold = \"LCtrl\", typing = \"other_hand\" }\n\
    J = { tap = \"J\", hold = \"RCtrl\", typing = \"other_hand\" }\n";

#[test]
fn a_key_of_the_other_hand_makes_a_hold() {
    let mut k = keyboard(HOME);
    assert_eq!(k.types("0 +A, 50 +K, 90 -K"), "+LShift +K -K");
    assert_eq!(k.types("100 -A"), "-LShift");
}

#[test]
fn a_key_of_the_same_hand_makes_a_tap_at_once() {
    let mut k = keyboard(HOME);
    // Slowly rolling: the limit would have made this Shift+D.
    let sent = k.types("0 +A, 150 +D");
    assert_eq!(sent, "+A +D");
    // Until its release A is an ordinary key.
    assert_eq!(k.types("260 -A, 300 -D"), "-A -D");
    // Nothing typed: time decides, so Shift and a click still work.
    assert_eq!(
        k.types("1000 +A, 1300 +D, 1310 -D, 1400 -A"),
        "+LShift +D -D -LShift"
    );
}

#[test]
fn two_modifiers_of_one_hand_can_be_held_together() {
    let mut k = keyboard(HOME);
    let sent = k.types("0 +A, 30 +S, 60 +K, 90 -K, 100 -S, 110 -A");
    assert_eq!(sent, "+LShift +LCtrl +K -K -LCtrl -LShift");
    // But typed one after the other they are letters.
    let sent = k.types("1000 +A, 1030 +S, 1060 -S, 1090 -A");
    assert_eq!(sent, "+A +S -S -A");
    let sent = k.types("2000 +A, 2030 +LCtrl, 2060 +K, 2070 -K, 2080 -LCtrl, 2090 -A");
    assert_eq!(sent, "+LShift +LCtrl +K -K -LCtrl -LShift");
}

#[test]
fn thumbs_and_unknown_keys_go_with_both_hands() {
    let mut k = keyboard(HOME);
    assert_eq!(
        k.types("0 +A, 50 +Space, 90 -Space, 100 -A"),
        "+LShift +Space -Space -LShift"
    );
    assert_eq!(
        k.types("200 +J, 250 +Mute, 290 -Mute, 300 -J"),
        "+RCtrl +Mute -Mute -RCtrl"
    );
    // Two of them are not one hand either.
    let mut k = keyboard("Space = { tap = \"Space\", hold = \"LCtrl\", typing = \"other_hand\" }");
    assert_eq!(
        k.types("0 +Space, 50 +Mute, 90 -Mute, 100 -Space"),
        "+LCtrl +Mute -Mute -LCtrl"
    );
}

#[test]
fn the_file_can_give_a_key_another_hand() {
    let typed = "0 +A, 50 +B, 90 -B, 100 -A";
    assert_eq!(keyboard(HOME).types(typed), "+A +B -B -A");
    let hands = format!("{HOME}[keyboard.hands]\nright = [\"B\"]\n");
    assert_eq!(keyboard(&hands).types(typed), "+LShift +B -B -LShift");
}

#[test]
fn a_tap_at_once_keeps_its_promises() {
    // It uses up a one-shot modifier, types over a held output, and a modifier
    // as a tap does not colour the next key.
    let mut k = keyboard(&format!("{HOME}Q = {{ once = \"LShift\" }}\nW = \"A\""));
    assert_eq!(
        k.types("0 +Q, 10 -Q, 20 +A, 30 +D"),
        "+LShift +A -LShift +D"
    );
    k.types("40 -A, 50 -D");
    assert_eq!(
        k.types("100 +W, 110 +A, 120 +D, 130 -W, 140 -A, 150 -D"),
        "+A -A +A +D -A -D"
    );
    let mut k = keyboard("A = { tap = \"LShift\", hold = \"LCtrl\", typing = \"other_hand\" }");
    assert_eq!(
        k.types("0 +A, 50 +D, 60 -D, 70 -A"),
        "+LShift -LShift +D -D"
    );
    let mut k = keyboard("A = { hold = \"LCtrl\", typing = \"other_hand\" }");
    assert_eq!(k.types("0 +A, 50 +D, 60 -D, 70 -A"), "+D -D");
}

const PAUSE: &str = "F = { tap = \"F\", hold = \"LCtrl\", pause = 150 }\n\
    G = { hold = \"LAlt\", pause = 150 }\n";

#[test]
fn in_the_middle_of_a_word_it_is_a_tap_at_once() {
    let mut k = keyboard(PAUSE);
    assert_eq!(k.types("0 +A, 60 -A, 149 +F"), "+A -A +F", "no delay");
    // It stays an ordinary key, however long it is held.
    assert_eq!(k.types("200 +B, 900 -F, 910 -B"), "+B -F -B");
    // After a pause it can be a hold.
    assert_eq!(
        k.types("1060 +F, 1100 +C, 1110 -C, 1120 -F"),
        "+LCtrl +C -C -LCtrl"
    );
    // Typing the same key twice counts, too.
    assert_eq!(k.types("2000 +F, 2050 -F, 2100 +F, 2500 -F"), "+F -F +F -F");
}

#[test]
fn only_what_was_typed_counts_for_the_pause() {
    let mut k = keyboard(PAUSE);
    let sent = k.types("0 +LShift, 50 +F, 300 -F, 310 -LShift");
    assert_eq!(
        sent, "+LShift +LCtrl -LCtrl -LShift",
        "a modifier is no typing"
    );
    // Without a tap key nothing happens at all.
    assert_eq!(k.types("1000 +A, 1010 -A, 1050 +G, 1400 -G"), "+A -A");
    // On another keyboard, too.
    k.on(1, 2_000_000, "A", true);
    k.on(0, 2_100_000, "F", true);
    assert_eq!(k.sent(), "+A +F");
}

#[test]
fn a_pause_is_measured_between_presses_even_if_a_key_waited() {
    let mut k = keyboard(
        "F = { tap = \"F\", hold = \"LCtrl\", pause = 150 }\n\
         J = { tap = \"J\", hold = \"LAlt\", after = 1000, typing = \"ignored\" }",
    );
    // J is typed at 400 but was pressed at 0; F was pressed 200 ms after that.
    let sent = k.types("0 +J, 200 +F, 400 -J, 410 -F");
    assert_eq!(sent, "+J -J +LCtrl -LCtrl");
}
