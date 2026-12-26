//! The findings of an outside look at the old engine (December 2026), typed on
//! the new one. The numbers are those of that list.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{keyboard, NAV};

/// Every key is up, and no modifier or layer is left.
#[track_caller]
fn sends(rules: &str, keys: &str, expected: &str) {
    let mut k = keyboard(rules);
    assert_eq!(k.types(keys), expected);
    assert_eq!(k.engine.held().count(), 0, "something stays down");
    assert!(k.engine.at_rest());
}

fn on(layer: &str, rule: &str) -> String {
    format!("\n[[keyboard.when]]\nlayer = \"{layer}\"\n[keyboard.when.keys]\n{rule}\n")
}

/// 1: released as what it was when it was pressed.
#[test]
fn a_layer_key_that_is_something_else_on_its_own_layer_lets_go() {
    let own = on("nav", "CapsLock = \"Escape\"\nH = \"Left\"");
    sends(
        &format!("CapsLock = {{ layer = \"nav\" }}\n{own}"),
        "0 +CapsLock, 10 +H, 20 -H, 50 -CapsLock, 60 +H, 70 -H",
        "+Left -Left +H -H",
    );
    // The same with a layer that another key switched on meanwhile.
    let other = on("num", "CapsLock = \"Escape\"");
    sends(
        &format!("CapsLock = {{ layer = \"nav\" }}\nRAlt = {{ layer = \"num\" }}\n{other}{NAV}"),
        "0 +CapsLock, 20 +RAlt, 40 -CapsLock, 60 -RAlt, 80 +H, 90 -H",
        "+H -H",
    );
}

/// 2: a one-shot key that is a plain modifier on a layer.
#[test]
fn a_waiting_one_shot_ends_when_its_key_is_another_modifier() {
    let layer = on("nav", "LShift = \"LCtrl\"");
    sends(
        &format!("LShift = {{ once = \"LShift\" }}\nRAlt = {{ layer = \"nav\" }}\n{layer}"),
        "0 +LShift, 30 -LShift, 60 +RAlt, 90 +LShift, 120 -LShift, 150 -RAlt, 200 +A, 230 -A",
        "+LShift -LShift +LCtrl -LCtrl +A -A",
    );
}

/// 3: the rule of the layer counts, whichever was used first.
#[test]
fn a_tap_hold_key_has_the_settings_of_its_layer() {
    let layer = on("nav", "Space = { tap = \"Enter\", hold = \"LCtrl\" }");
    sends(
        &format!(
            "Space = {{ tap = \"Space\", hold = \"LShift\" }}\nRAlt = {{ layer = \"nav\" }}\n{layer}"
        ),
        "0 +Space, 50 -Space, 100 +RAlt, 150 +Space, 200 -Space, 250 -RAlt, 300 +Space, 320 -Space",
        "+Space -Space +Enter -Enter +Space -Space",
    );
}

/// 3: the old engine had room for 32 tap-hold keys.
#[test]
fn any_number_of_keys_can_be_tap_hold_keys() {
    let names = ('A'..='Z').map(String::from);
    let names: Vec<_> = names.chain((0..=9).map(|n| format!("Num{n}"))).collect();
    assert!(names.len() > 34);
    let rule = |n: &String| format!("{n} = {{ tap = \"{n}\", hold = \"LCtrl\" }}\n");
    let rules: String = names.iter().map(rule).collect();
    let typed = |(at, n): (usize, &String)| format!("{} +{n}, {} -{n}", at * 100, at * 100 + 40);
    let typed: Vec<_> = names.iter().enumerate().map(typed).collect();
    let expected: Vec<_> = names.iter().map(|n| format!("+{n} -{n}")).collect();
    sends(&rules, &typed.join(", "), &expected.join(" "));
}

/// 4: two keys hold one layer.
#[test]
fn a_layer_stays_while_one_of_its_two_keys_is_down() {
    sends(
        &format!("LAlt = {{ layer = \"nav\" }}\nRAlt = {{ layer = \"nav\" }}\n{NAV}"),
        "0 +LAlt, 50 +RAlt, 100 -LAlt, 150 +H, 200 -H, 250 -RAlt, 300 +H, 310 -H",
        "+Left -Left +H -H",
    );
}

/// 10: the first of two tap-hold keys goes up while the second is undecided.
#[test]
fn the_layer_of_the_first_tap_hold_key_counts_for_a_key_typed_under_it() {
    sends(
        &format!(
            "Space = {{ tap = \"Space\", hold_layer = \"nav\" }}\n\
             F = {{ tap = \"F\", hold = \"LCtrl\" }}\n{NAV}"
        ),
        "0 +Space, 250 +F, 280 +H, 300 -Space, 320 -H, 340 -F",
        "+LCtrl +Left -Left -LCtrl",
    );
}

/// 11: the same with a plain layer key.
#[test]
fn a_layer_key_let_go_before_a_waiting_key_counts_for_a_key_typed_under_it() {
    sends(
        &format!(
            "CapsLock = {{ layer = \"nav\" }}\nF = {{ tap = \"F\", hold = \"LCtrl\" }}\n{NAV}"
        ),
        "0 +CapsLock, 10 +F, 20 +H, 30 -CapsLock, 40 -H, 60 -F",
        "+LCtrl +Left -Left -LCtrl",
    );
}

/// 12: a modifier made by the second of two tap-hold keys goes up after the
/// letter that was typed under it.
#[test]
fn a_modifier_does_not_end_before_the_letter_typed_under_it() {
    sends(
        "A = { tap = \"A\", hold = \"LAlt\", after = 250, typing = \"ignored\" }\n\
         J = { tap = \"J\", hold = \"RShift\", after = 150 }",
        "0 +A, 20 +J, 180 +K, 195 -J, 210 -K, 230 -A",
        "+A -A +RShift +K -RShift -K",
    );
}
