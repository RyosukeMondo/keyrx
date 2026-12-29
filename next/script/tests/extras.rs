//! The functions for what the old engine could not do.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::inside;
use keyrx_engine::{RuleId, Term};

const WRONG: &[(&str, &str)] = &[
    (
        "tap_hold(\"F\", \"VK_F\", \"VK_LShift\", 200, #{ pauze: 150 });",
        "tap_hold() has no option \"pauze\"; did you mean \"pause\"?",
    ),
    (
        "tap_hold(\"F\", \"VK_F\", \"VK_LShift\", 200, #{ on_press: true });",
        "tap_hold() has no option \"on_press\"; it can have other_hand and \
         at_once and pause",
    ),
    (
        "tap_hold(\"F\", \"VK_F\", \"VK_LShift\", #{ other_hand: true, at_once: true });",
        "\"other_hand\" and \"at_once\" are two answers to one question; remove one of the two",
    ),
    (
        "map(\"F\", without_shift(with_shift(\"VK_F\")));",
        "without_shift() cannot press Shift itself",
    ),
    (
        "when_start(\"HELD_LShift\");",
        "\"HELD_LShift\" is not a condition; write one of \"HELD_Shift\", \"HELD_Ctrl\", \"HELD_Alt\", \
         \"HELD_Meta\"",
    ),
    (
        "exact_modifiers();\nexact_modifiers();",
        "exact_modifiers() was called already (line 1); remove one of the two",
    ),
    (
        "tap_hold(\"F\", \"VK_F\", \"VK_LShift\", 200, #{ other_hand: 1 });",
        "\"other_hand\" of tap_hold() is true or false, not a number",
    ),
    (
        "tap_hold(\"F\", \"VK_F\", \"VK_LShift\", 200, #{ pause: -1 });",
        "\"pause\" of tap_hold() is in milliseconds, 0 to 65535",
    ),
    (
        "tap_hold_timeout_only(\"F\", \"VK_F\", \"VK_LShift\", 200, #{ other_hand: true });",
        "tap_hold_timeout_only() has no option \"other_hand\"; it can have pause",
    ),
    (
        "tap_hold(\"F\", \"VK_F\", \"VK_LShift\", 200, 150);",
        "in tap_hold(key, tap, hold, milliseconds, options), \"options\" is an object map such as \
         #{ pause: 150 }, not a number",
    ),
    (
        "one_shot(\"LShift\", \"VK_LShift\", 0, #{ within: 1 });",
        "one_shot() has no option \"within\"; it can have after",
    ),
    (
        "chord([\"J\"], \"VK_A\");",
        "a chord has 2 to 10 keys, not 1",
    ),
    (
        "chord([\"J\", \"1\", \"Num1\"], \"VK_A\");",
        "\"Num1\" is twice in this chord",
    ),
    (
        "chord([\"J\", 1], \"VK_A\");",
        "chord() takes a list of names in quotes, not a number",
    ),
    (
        "chord([\"J\", \"K\"], \"VK_A\");\nchord([\"K\", \"J\"], \"VK_B\");",
        "K+J already has a rule in this block (line 1); remove one of the two",
    ),
    (
        "chord_within(0);",
        "the time of chord_within() is in milliseconds, 1 to 65535, not 0",
    ),
    (
        "chord_within(40);\nchord_within(50);",
        "chord_within() was called already (line 1); remove one of the two",
    ),
    (
        "hands(\"lef\", [\"B\"]);",
        "a hand is \"left\", \"right\" or \"either\", not \"lef\"",
    ),
    (
        "hands(\"left\", [\"B\"]);\nhands(\"right\", [\"B\"]);",
        "B was given a hand already (line 1); remove one of the two",
    ),
    (
        "when_start(\"IME\");\nhands(\"left\", [\"B\"]);",
        "hands() is for the whole keyboard; write it before the when_start in line 1",
    ),
    (
        "when_app_start([]);",
        "when_app_start() takes 1 to 16 applications, not 0",
    ),
    (
        "when_app_start(\"!\");",
        "an application needs a name here, such as \"firefox*\"",
    ),
    (
        "when_not_start(\"APP_!a\");",
        "an application needs a name here, such as \"firefox*\"",
    ),
    (
        "when_start([\"APP_a\", \"APP_b\"]);",
        "when_start([...]) asks for all of its conditions at once; for one of several \
         applications write when_app_start([\"code*\", \"firefox*\"])",
    ),
    (
        "when_app_start(\"a\");",
        "this when_app_start is never closed; add when_app_end() before the device_end in line 2",
    ),
];

#[test]
fn every_mistake_is_explained() {
    for (script, wanted) in WRONG {
        let got = inside(script).map_or_else(|p| p.message, |_| "accepted".into());
        assert_eq!(got, *wanted, "{script}");
    }
}

#[test]
fn chords_are_hidden_and_unreachable_like_other_rules() {
    let script = inside(
        "map(\"CapsLock\", \"MD_00\");\n\
         when_start(\"MD_01\"); chord([\"J\", \"K\"], \"VK_A\"); when_end();\n\
         when_start(\"MD_00\"); chord([\"J\", \"K\"], \"VK_B\"); map(\"J\", \"VK_1\"); when_end();\n\
         when_start([\"MD_00\"]); chord([\"K\", \"J\"], \"VK_C\"); when_end();",
    )
    .unwrap();
    let notes: Vec<_> = script.notes.iter().map(ToString::to_string).collect();
    assert_eq!(
        notes,
        [
            "main.rhai:4: this rule never applies, because the one in line 3 always comes first",
            "main.rhai:2: no key switches on MD_01, so the rules for it never apply",
        ]
    );
    let block = &script.keymap.blocks[0];
    assert_eq!(block.rules().len(), 3);
    let (id, chord) = block.chords().next().unwrap();
    assert_eq!((id, chord.line), (RuleId(0), 3));
}

#[test]
fn an_application_can_be_excluded() {
    let when = |start: &str, end: &str| {
        let script = inside(&format!("{start}; map(\"J\", \"VK_K\"); {end}();")).unwrap();
        script.keymap.blocks[0].rules()[0].when.clone()
    };
    let not = [Term::App(vec!["Mail".into()], false)];
    assert_eq!(when("when_not_start(\"APP_Mail\")", "when_not_end"), not);
    assert_eq!(when("when_app_start(\"!Mail\")", "when_app_end"), not);
}

/// A script from before these functions existed can have its own of that name.
#[test]
fn a_function_of_the_script_wins_over_a_new_one() {
    let script = inside(
        "fn chord(keys, to) { for k in keys { map(k, to); } }\nchord([\"J\", \"K\"], \"VK_A\");",
    )
    .unwrap();
    let block = &script.keymap.blocks[0];
    assert_eq!((block.rules().len(), block.chords().count()), (2, 0));
}
