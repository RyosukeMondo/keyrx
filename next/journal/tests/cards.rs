//! What the explanation of a key says, for typing chosen by hand.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use common::*;
use keyrx_journal::{explain, replay, replay_until, Event, Kind, Language, Recording, What};

#[test]
fn it_says_how_a_modifier_for_one_key_ended() {
    let end = |then: &[(u64, &str, bool)]| {
        let tapped = [(0, "RShift", true), (9, "RShift", false)];
        let recording = typed(&[&tapped, then].concat());
        let card = cards(&recording, &layout()).remove(0);
        let steps: Vec<_> = card.steps.into_iter().map(|s| s.text).collect();
        steps.join(" ")
    };
    assert!(end(&[]).contains("its time ran out"));
    let again = end(&[(100, "RShift", true), (110, "RShift", false)]);
    assert!(again.contains("its key was pressed again"), "{again}");
    assert!(end(&[(100, "H", true)]).contains("was for one key only"));
}

#[test]
fn the_end_of_a_modifier_is_told_on_each_keyboard() {
    // Both keyboards tap RShift; the first one types H, which uses up both.
    let mut recording = typed(&[
        (0, "RShift", true),
        (10, "RShift", false),
        (20, "RShift", true),
        (30, "RShift", false),
        (100, "H", true),
    ]);
    recording.keyboards.push(vec!["second".into()]);
    for event in &mut recording.events[2..4] {
        if let What::Key { keyboard, .. } = &mut event.what {
            *keyboard = 1;
        }
    }
    let cards = cards(&recording, &layout());
    let ended = |card: &keyrx_journal::Card| {
        let end = |s: &&keyrx_journal::Step| s.text.contains("one key only");
        card.steps.iter().find(end).map(|s| s.at)
    };
    assert_eq!(ended(&cards[0]), Some(100_000));
    assert_eq!(ended(&cards[1]), Some(100_000));
}

#[test]
fn a_tap_is_blamed_only_for_the_layer_it_would_have_switched_on() {
    let text = LAYOUT.replace(
        "Q = \"Quote\"",
        "Q = { tap = \"Q\", hold_layer = \"other\" }",
    );
    let keymap = Arc::new(keyrx_config::parse(&text).unwrap());
    let because = |first: &str| {
        let keys = [(0, first, true), (50, "H", true), (90, first, false)];
        cards(&typed(&keys), &keymap).remove(1).because
    };
    assert!(because("Space").contains("Space was down"));
    let other = because("Q");
    assert!(!other.contains("was down"), "{other}");
    assert!(other.contains("layer nav off"), "{other}");
}

#[test]
fn a_waiting_key_was_released_when_it_was_released() {
    let recording = typed(&[
        (0, "F", true),
        (50, "H", true),
        (90, "H", false),
        (200, "F", false),
    ]);
    let cards = cards(&recording, &layout());
    assert_eq!(cards[1].released, Some(90_000));
    assert_eq!(cards[1].waited, 150_000);
}

#[test]
fn a_key_typed_twice_while_waiting_has_two_cards() {
    let recording = typed(&[
        (0, "F", true),
        (50, "B", true),
        (100, "B", false),
        (150, "B", true),
        (180, "B", false),
        (500, "F", false),
    ]);
    let cards = cards(&recording, &layout());
    let times: Vec<_> = cards
        .iter()
        .map(|c| {
            (
                c.pressed / 1000,
                c.released.map(|at| at / 1000),
                c.waited / 1000,
            )
        })
        .collect();
    assert_eq!(
        times,
        [
            (0, Some(500), 0),
            (50, Some(100), 150),
            (150, Some(180), 50)
        ]
    );
}

#[test]
fn a_one_shot_that_is_taken_back_says_so() {
    let recording = typed(&[
        (0, "RShift", true),
        (10, "RShift", false),
        (100, "RShift", true),
        (110, "RShift", false),
    ]);
    let cards = cards(&recording, &layout());
    assert_eq!(cards[0].sent, ["RShift"]);
    assert!(cards[1].because.contains("Pressed again"), "{cards:?}");
    assert!(cards[1].sent.is_empty());
}

#[test]
fn a_tap_hold_key_pressed_twice_while_waiting_has_its_own_answers() {
    let recording = typed(&[
        (0, "F", true),
        (20, "CapsLock", true),
        (60, "CapsLock", false),
        (100, "CapsLock", true),
        (140, "CapsLock", false),
        (170, "F", false),
    ]);
    let cards = cards(&recording, &layout());
    for card in &cards[1..] {
        assert_eq!((card.kind, card.sent.len()), (Kind::Tap, 1), "{card:?}");
    }
}

#[test]
fn a_repeating_key_has_one_card() {
    let recording = typed(&[
        (0, "Space", true),
        (500, "Space", true),
        (600, "Space", false),
        (1000, "Space", true),
        (1080, "Space", false),
    ]);
    let cards = cards(&recording, &layout());
    let kinds: Vec<_> = cards.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, [Kind::Hold, Kind::Tap]);
}

#[test]
fn a_key_that_waits_twice_keeps_its_release_time() {
    let text = LAYOUT.replace(
        "Q = \"Quote\"",
        "Q = { tap = \"Q\", hold = \"LAlt\", typing = \"ignored\" }",
    );
    let keymap = Arc::new(keyrx_config::parse(&text).unwrap());
    let recording = typed(&[
        (0, "F", true),
        (60, "Q", true),
        (90, "L", true),
        (130, "L", false),
        (170, "L", true),
        (320, "L", false),
    ]);
    let released: Vec<_> = cards(&recording, &keymap)[2..]
        .iter()
        .map(|c| c.released)
        .collect();
    assert_eq!(released, [Some(130_000), Some(320_000)]);
}

#[test]
fn a_key_still_waiting_is_not_explained_as_decided() {
    let (recording, keymap) = (typed(&[(0, "Space", true)]), layout());
    let kind = |now| {
        let handled = replay_until(&recording, &keymap, now);
        let cards = explain(&recording, &handled, &keymap, Language::English);
        (cards[0].kind, cards[0].because.is_empty())
    };
    assert_eq!(kind(199_000), (Kind::Undecided, false));
    assert_eq!(kind(200_000), (Kind::Hold, false));
}

#[test]
fn an_unplugged_keyboard_is_recorded() {
    let mut recording = typed(&[(0, "Space", true), (20, "H", true)]);
    let what = What::Unplugged { keyboard: 0 };
    recording.events.push(Event { at: 40_000, what });
    let text = recording.to_text().unwrap();
    let recording = Recording::from_text(&text).unwrap();
    for card in cards(&recording, &layout()) {
        assert!(card.because.contains("unplugged"), "{card:?}");
        assert!(card.sent.is_empty(), "{card:?}");
    }
}

#[test]
fn it_says_why_space_and_h_were_typed_instead_of_left() {
    let recording = typed(&[
        (0, "Space", true),
        (90, "H", true),
        (162, "Space", false),
        (200, "H", false),
        (1000, "Space", true),
        (1090, "H", true),
        (1150, "H", false),
        (1200, "Space", false),
    ]);
    let keymap = layout();
    let cards = explain(
        &recording,
        &replay(&recording, &keymap),
        &keymap,
        Language::English,
    );
    let short: Vec<_> = cards
        .iter()
        .map(|c| (&*c.key, c.kind, c.sent.join(" ")))
        .collect();
    assert_eq!(
        short,
        [
            ("Space", Kind::Tap, "Space".into()),
            ("H", Kind::Unchanged, "H".into()),
            ("Space", Kind::Hold, String::new()),
            ("H", Kind::Rule, "Left".into()),
        ]
    );
    assert_eq!(
        cards[0].because,
        "Tap: released after 162 ms. 38 ms more would have made it a hold (limit 200 ms)."
    );
    assert_eq!(cards[0].line, Some(5));
    assert_eq!(cards[1].waited, 72_000);
    assert!(
        cards[1].because.contains("layer nav off"),
        "{}",
        cards[1].because
    );
    assert!(
        cards[1].because.contains("Space was down when"),
        "{}",
        cards[1].because
    );
    assert!(
        cards[2]
            .because
            .contains("H was pressed and released while"),
        "{}",
        cards[2].because
    );
    assert_eq!(cards[3].line, Some(13));
    assert_eq!(cards[3].released, Some(1_150_000));
    let japanese = explain(
        &recording,
        &replay(&recording, &keymap),
        &keymap,
        Language::Japanese,
    );
    assert!(japanese[0].because.contains("あと 38 ミリ秒"));
}

#[test]
fn a_key_that_sends_nothing_new_says_why() {
    let text = LAYOUT.replace("Q = \"Quote\"", "Q = \"LCtrl\"\nN = \"LCtrl\"");
    let keymap = Arc::new(keyrx_config::parse(&text).unwrap());
    let recording = typed(&[(0, "Q", true), (10, "LCtrl", true), (20, "N", true)]);
    let cards = cards(&recording, &keymap);
    assert_eq!(cards[1].because, "LCtrl is already down; nothing sent.");
    assert!(cards[2]
        .because
        .ends_with("LCtrl is already down; nothing sent."));
}

#[test]
fn a_capital_after_shift_was_released_is_explained() {
    let recording = typed(&[
        (0, "LShift", true),
        (50, "F", true),
        (80, "LShift", false),
        (100, "F", false),
    ]);
    let cards = cards(&recording, &layout());
    let because = &cards[1].because;
    assert!(because.starts_with("Tap"), "{because}");
    assert!(because.contains("LShift was released first"), "{because}");
    assert_eq!(cards[0].released, Some(80_000));
    let waited = |s: &keyrx_journal::Step| s.text.contains("F was pressed before that");
    assert!(cards[0].steps.iter().any(waited), "{:?}", cards[0]);
}

#[test]
fn a_one_shot_that_outlasts_its_time_says_for_which_key() {
    let recording = typed(&[
        (0, "RShift", true),
        (10, "RShift", false),
        (900, "CapsLock", true),
        (1000, "CapsLock", false),
    ]);
    let cards = cards(&recording, &layout());
    let says = |card: usize, text: &str| {
        let steps = &cards[card].steps;
        assert!(steps.iter().any(|s| s.text.contains(text)), "{steps:?}");
    };
    says(0, "CapsLock was pressed in time");
    says(0, "was for one key only");
    says(1, "RShift was waiting for a key");
}

#[test]
fn a_one_shot_used_while_down_says_that_nothing_waits() {
    let mut recording = typed(&[(0, "RShift", true), (50, "H", true), (100, "RShift", false)]);
    let last = |recording: &Recording| {
        let card = cards(recording, &layout()).remove(0);
        let steps = card.steps.into_iter().map(|s| s.text);
        steps.collect::<Vec<_>>().join(" ")
    };
    assert!(last(&recording).contains("Another key was typed while it was down"));
    recording.keyboards.push(vec!["second".into()]);
    if let What::Key { keyboard, .. } = &mut recording.events[1].what {
        *keyboard = 1;
    }
    assert!(last(&recording).contains("on another keyboard while it was down"));
}

#[test]
fn a_key_that_waited_for_another_keyboard_says_so() {
    let mut recording = typed(&[(0, "Space", true), (50, "H", true), (90, "H", false)]);
    recording.keyboards.push(vec!["second".into()]);
    for event in &mut recording.events[1..] {
        if let What::Key { keyboard, .. } = &mut event.what {
            *keyboard = 1;
        }
    }
    let cards = cards(&recording, &layout());
    let step = &cards[1].steps[0].text;
    assert!(step.contains("Space on another keyboard"), "{step}");
    assert_eq!(
        (cards[1].waited, &*cards[1].sent),
        (40_000, &["Left".to_owned()][..])
    );
}

#[test]
fn a_one_shot_held_for_long_says_why_nothing_waits() {
    let keys = [
        (0, "RShift", true),
        (620, "RShift", false),
        (700, "H", true),
    ];
    let cards = cards(&typed(&keys), &layout());
    let because = &cards[0].because;
    assert!(because.starts_with("Held for 620 ms"), "{because}");
    assert!(because.contains("shorter than 200 ms"), "{because}");
}

#[test]
fn a_key_typed_while_another_holds_it_says_so() {
    let recording = typed(&[
        (0, "Escape", true),
        (10, "CapsLock", true),
        (50, "CapsLock", false),
    ]);
    let card = cards(&recording, &layout()).remove(1);
    assert_eq!(card.sent, ["Escape"]);
    let again = |s: &keyrx_journal::Step| s.text.starts_with("Something else holds Escape");
    assert!(card.steps.iter().any(again), "{card:?}");
}

#[test]
fn a_tap_because_of_the_same_hand_names_the_key() {
    let text = LAYOUT.replace("typing = \"ignored\"", "typing = \"other_hand\"");
    let keymap = Arc::new(keyrx_config::parse(&text).unwrap());
    let recording = typed(&[(0, "F", true), (150, "D", true), (260, "F", false)]);
    let card = cards(&recording, &keymap).remove(0);
    assert_eq!((card.kind, &*card.sent), (Kind::Tap, &["F".to_owned()][..]));
    assert!(
        card.because.contains("D of the same hand"),
        "{}",
        card.because
    );
    assert_eq!(card.released, Some(260_000));
}

#[test]
fn a_tap_in_the_middle_of_a_word_says_so() {
    let text = LAYOUT.replace("typing = \"ignored\"", "pause = 150");
    let keymap = Arc::new(keyrx_config::parse(&text).unwrap());
    let recording = typed(&[(0, "D", true), (80, "F", true), (500, "F", false)]);
    let card = cards(&recording, &keymap).remove(1);
    assert_eq!(card.kind, Kind::Tap);
    let says = "Tap at once: a key was typed only 80 ms before (a hold needs a pause of 150 ms).";
    assert_eq!(card.because, says);
}
