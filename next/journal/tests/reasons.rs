//! Examples of what a reader wants to know, with the facts behind it. That
//! every sentence is true in every case is checked by the test `truth`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use common::*;
use keyrx_engine::Keymap;
use keyrx_journal::facts::facts;
use keyrx_journal::{explain, replay, Card, Language, Recording};
use serde_json::{json, Value};

fn keymap(keys: &str) -> Arc<Keymap> {
    let text = format!(
        "version = 1
[[keyboard]]
match = \"*\"
[keyboard.keys]
{keys}
"
    );
    Arc::new(keyrx_config::parse(&text).unwrap())
}

fn all_steps(card: &Card) -> Vec<&str> {
    card.steps.iter().map(|s| s.text.as_str()).collect()
}

fn says(card: &Card, step: &str) {
    assert!(all_steps(card).contains(&step), "{:#?}", card.steps);
}

/// The facts called `what` about the press with the number `at`.
fn told(recording: &Recording, keymap: &Arc<Keymap>, at: usize, what: &str) -> Vec<Value> {
    let handled = replay(recording, keymap);
    let mut facts = facts(recording, &handled, keymap).swap_remove(at);
    facts.retain(|f| f["what"] == what);
    facts
}

/// The line of the rule that a fact names.
fn line(keymap: &Keymap, rule: &Value) -> u32 {
    let at = |name: &str| usize::try_from(rule[name].as_u64().unwrap()).unwrap();
    keymap.blocks[at("block")].rules()[at("rule")].line
}

const SAME_HAND: &str = r#"S = { tap = "S", hold_layer = "nav", typing = "other_hand" }
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
D = "Left""#;

#[test]
fn a_layer_key_that_became_a_tap_by_its_own_hand_was_not_released_too_soon() {
    let keymap = keymap(SAME_HAND);
    let recording = typed(&[
        (0, "S", true),
        (50, "D", true),
        (90, "D", false),
        (300, "S", false),
    ]);
    let cards = cards(&recording, &keymap);
    assert_eq!(cards[1].sent, ["D"]);
    let because = &cards[1].because;
    assert!(!because.contains("too soon"), "{because}");
    assert!(
        because.contains("D of the same hand made it a tap"),
        "{because}"
    );
    let passed = told(&recording, &keymap, 1, "passed_through");
    assert_eq!(passed[0]["was_tap"]["key"], "S");
    assert_eq!(passed[0]["was_tap"]["why"], "same_hand");
    assert_eq!(line(&keymap, &passed[0]["was_tap"]["rule"]), 9);
}

const PAIRS: &str = "\"J+K\" = \"Escape\"\n\"L+H\" = \"Tab\"";

#[test]
fn a_key_of_another_chord_is_not_said_to_belong_to_none() {
    let keymap = keymap(PAIRS);
    let mut recording = typed(&[(0, "J", true), (20, "L", true)]);
    let says_no = "No chord: L was pressed, and no chord here has it together with J.";
    says(&cards(&recording, &keymap)[0], says_no);
    let alone = told(&recording, &keymap, 0, "alone");
    assert_eq!(
        (&alone[0]["why"], &alone[0]["keyboard"]),
        (&json!("other_key"), &json!(0))
    );

    // The right key on another keyboard.
    recording = typed(&[(0, "J", true), (20, "K", true)]);
    recording.keyboards.push(vec!["Another".into()]);
    if let keyrx_journal::What::Key { keyboard, .. } = &mut recording.events[1].what {
        *keyboard = 1;
    }
    let says_where =
        "No chord: K was pressed on another keyboard, and a chord is made on one keyboard.";
    says(&cards(&recording, &keymap)[0], says_where);
    assert_eq!(told(&recording, &keymap, 0, "alone")[0]["keyboard"], 1);
}

#[test]
fn a_second_key_that_came_too_late_is_named_on_both_cards() {
    let keymap = keymap(PAIRS);
    let typed_after = |ms| typed(&[(0, "J", true), (ms, "K", true)]);
    let recording = typed_after(80);
    let late =
        "K came 80 ms after J: 30 ms too late for the chord J+K → Escape [line 5] (limit 50 ms).";
    let cards_now = cards(&recording, &keymap);
    for (at, card) in cards_now.iter().enumerate() {
        says(card, late);
        assert!(card.because.ends_with(late), "{}", card.because);
        let fact = &told(&recording, &keymap, at, "too_late")[0];
        assert_eq!((&fact["key"], &fact["first"]), (&json!("K"), &json!("J")));
        assert_eq!(
            (&fact["after"], &fact["within"]),
            (&json!(80_000), &json!(50_000))
        );
        assert_eq!(line(&keymap, &fact["rule"]), 5);
    }
    let japanese = explain(
        &recording,
        &replay(&recording, &keymap),
        &keymap,
        Language::Japanese,
    );
    assert!(
        japanese[0].because.contains("30 ミリ秒遅れて"),
        "{}",
        japanese[0].because
    );

    // Much later it was hardly meant: a step says so, the answer does not.
    let slow = cards(&typed_after(900), &keymap);
    assert!(all_steps(&slow[1]).iter().any(|s| s.contains("too late")));
    assert!(!slow[1].because.contains("too late"), "{}", slow[1].because);
    // In time, or after J is up, nothing was late.
    let up = typed(&[(0, "J", true), (60, "J", false), (80, "K", true)]);
    for recording in [typed_after(49), up] {
        assert!(told(&recording, &keymap, 1, "too_late").is_empty());
    }
}

/// J+K is complete, but waits for S and L; then K has gone to it, and S waits
/// for K in vain.
#[test]
fn a_chord_finished_while_another_key_waited() {
    let keymap = keymap(
        "S = { tap = \"S\", hold = \"LCtrl\" }\n\"J+K\" = \"LShift\"\n\
         \"J+K+S+L\" = \"Tab\"\n\"S+K\" = \"Escape\"",
    );
    let recording = typed(&[
        (0, "J", true),
        (10, "S", true),
        (20, "K", true),
        (80, "K", false),
        (90, "S", false),
        (99, "J", false),
    ]);
    let cards = cards(&recording, &keymap);
    says(
        &cards[1],
        "No chord: a key of each of these had gone to another chord: S+K.",
    );
    let alone = &told(&recording, &keymap, 1, "alone")[0];
    assert_eq!(line(&keymap, &alone["taken"][0]), 8);
    assert_eq!(alone["taken"].as_array().unwrap().len(), 1);
    let counts = "K was released first, but still counts: its chord with J began before this key.";
    let said = all_steps(&cards[1])
        .iter()
        .filter(|s| **s == counts)
        .count();
    assert_eq!(said, 1, "{:#?}", cards[1]);
    assert_eq!(
        told(&recording, &keymap, 1, "still_counts")[0]["chord_of"],
        "J"
    );
}

#[test]
fn numbers_behind_an_answer_are_among_the_facts() {
    let keymap = keymap(
        "A = { tap = \"A\", hold = \"LCtrl\", pause = 150 }\n\
         RShift = { once = \"RShift\", within = 900 }",
    );
    let recording = typed(&[
        (0, "B", true),
        (30, "B", false),
        (70, "A", true),
        (90, "A", false),
        (1000, "RShift", true),
        (1900, "RShift", false),
    ]);
    let decided = &told(&recording, &keymap, 1, "decided")[0];
    assert_eq!(decided["why"], "just_typed");
    assert_eq!(
        (&decided["ago"], &decided["pause"]),
        (&json!(70_000), &json!(150_000))
    );
    let held = &told(&recording, &keymap, 2, "not_latched")[0];
    assert_eq!(
        (&held["why"], &held["after"]),
        (&json!("held"), &json!(900_000))
    );
    assert!(held["limit"].as_u64().unwrap() <= 900_000);
}
