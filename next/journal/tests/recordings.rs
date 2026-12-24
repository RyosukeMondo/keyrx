//! A recording gives the same decisions again, masked or not.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use common::*;
use keyrx_engine::Decision;
use keyrx_journal::{
    explain, mask, replay, replay_until, telling_keys, Event, Kind, Language, Recording, What,
};
use proptest::prelude::*;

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
fn a_masked_file_does_not_name_what_was_typed() {
    let password = ["H", "U", "N", "T", "E", "R", "Num2"];
    let mut events = vec![(0, "LShift", true)];
    for (i, name) in (1u64..).zip(password) {
        events.push((i * 100, name, true));
        events.push((i * 100 + 50, name, false));
    }
    events.push((900, "LShift", false));
    let text = mask(&typed(&events), &layout()).to_text().unwrap();
    for name in password {
        assert!(!text.contains(&format!("\"{name}\"")), "{name} in {text}");
    }
    assert!(text.contains("\"LShift\""));
    // Every one of them is just "a key": not even repeats can be told apart.
    assert_eq!(text.matches("\"#0\"").count(), 14);
    // These decide something and can type something, so they stay readable;
    // the user is told.
    let telling = ["F", "Q", "CapsLock", "Space"].map(key);
    let mut found = telling_keys(&layout());
    found.sort_by_key(|k| telling.iter().position(|t| t == k));
    assert_eq!(found, telling);
}

#[test]
fn a_letter_that_is_a_layer_key_only_sometimes_is_a_telling_key() {
    let text = LAYOUT.replace("Q = \"LShift\"", "J = { layer = \"nav\" }");
    let keymap = keyrx_config::parse(&text).unwrap();
    assert!(telling_keys(&keymap).contains(&key("J")));
    assert!(!telling_keys(&keymap).contains(&key("H")));
}

#[test]
fn hidden_keys_that_overlap_stay_apart() {
    let recording = typed(&[
        (0, "A", true),
        (10, "B", true),
        (20, "A", false),
        (30, "C", true),
        (40, "B", false),
        (50, "C", false),
    ]);
    let text = mask(&recording, &layout()).to_text().unwrap();
    let keys: Vec<_> = text
        .lines()
        .skip(1)
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    assert_eq!(keys, ["#0", "#1", "#0", "#0", "#1", "#0"]);
}

#[test]
fn a_masked_file_has_patterns_instead_of_names() {
    let text = LAYOUT.replace(
        "layer = \"nav\"\n[k",
        "layer = \"nav\"\ndevice = \"*pad*\"\n[k",
    );
    let keymap = keyrx_config::parse(&text).unwrap();
    let mut recording = typed(&[(0, "H", true)]);
    recording.keyboards = vec![
        vec!["Numpad SN-1234".into(), "usb-1".into()],
        vec!["usb-2".into()],
    ];
    let masked = mask(&recording, &keymap);
    assert_eq!(
        masked.keyboards,
        [vec!["*".to_owned(), "*pad*".into()], vec!["*".into()]]
    );
}

#[test]
fn a_hidden_key_is_not_called_a_key_without_a_rule() {
    let masked = mask(&typed(&[(0, "H", true), (9, "H", false)]), &layout());
    let card = cards(&masked, &layout()).remove(0);
    assert_eq!(card.kind, Kind::Hidden);
    assert!(card.because.starts_with("Hidden"), "{}", card.because);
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
    assert!(again.contains("is taken back"), "{again}");
    assert!(end(&[(100, "H", true)]).contains("was for one key only"));
}

#[test]
fn the_end_of_a_modifier_belongs_to_its_own_keyboard() {
    // Both keyboards tap RShift; the first one's is used by H.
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
    assert_eq!(ended(&cards[1]), None);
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
fn a_broken_file_says_where() {
    let good = typed(&[(0, "A", true), (5, "A", false)]).to_text().unwrap();
    let line = |text: &str| Recording::from_text(text).unwrap_err().line;
    assert_eq!(line(""), 1);
    assert_eq!(line(&good.replace("5000", "\"x\"")), 3);
    assert_eq!(line(&good.replace("\"A\",0", "\"Aa\",0")), 3);
    assert_eq!(line(&format!("{good}[1,0,\"A\",1]")), 4);
    assert_eq!(line(&good.replace("[5000,0,", "[5000,7,")), 3);
    assert_eq!(line(&good.replace("[5000,", &format!("[{},", u64::MAX))), 3);
    assert_eq!(line(&good.replace("[5000,0,", "[5000,\"x\",")), 3);
}

/// When which tap-hold key became what: the part a masked recording must keep.
fn decisions(recording: &Recording) -> Vec<(u64, Decision)> {
    let handled = replay(recording, &layout());
    let all = handled.into_iter().flat_map(|h| h.decisions);
    let kept = all.filter_map(|(at, _, decision)| match decision {
        Decision::Decided {
            key,
            rule,
            outcome,
            after,
            limit,
            ..
        } => {
            // The key that was typed meanwhile is masked: compare without it.
            let why = keyrx_engine::Why::TimeUp;
            Some((
                at,
                Decision::Decided {
                    key,
                    rule,
                    outcome,
                    why,
                    after,
                    limit,
                },
            ))
        }
        Decision::Layer { .. } | Decision::Latched { .. } | Decision::Unlatched { .. } => {
            Some((at, decision))
        }
        _ => None,
    });
    kept.collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    #[test]
    fn a_file_reads_back_the_same(recording in recording(99)) {
        let text = recording.to_text().unwrap();
        prop_assert_eq!(Recording::from_text(&text).unwrap(), recording);
    }

    #[test]
    fn masking_changes_no_decision(recording in recording(99)) {
        let masked = mask(&recording, &layout());
        let text = masked.to_text().unwrap();
        prop_assert_eq!(decisions(&Recording::from_text(&text).unwrap()), decisions(&recording));
    }

    #[test]
    fn every_key_gets_a_finished_explanation(recording in recording(99)) {
        let keymap = layout();
        let cards = explain(&recording, &replay(&recording, &keymap), &keymap, Language::English);
        let presses = recording.events.iter().filter(|e| matches!(e.what, What::Key { press: true, .. })).count();
        prop_assert_eq!(cards.len(), presses);
        for card in cards {
            prop_assert!(!card.because.is_empty(), "{:?}", card);
            if card.released.is_some() {
                prop_assert_ne!(card.kind, Kind::Undecided, "{:?}", card);
            }
        }
    }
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
    assert!(cards[1].because.contains("Pressed again"), "{cards:?}");
    assert!(cards[1].sent.is_empty());
}

#[test]
fn a_key_whose_hold_types_a_letter_is_a_telling_key() {
    let text = LAYOUT.replace("hold = \"LShift\"", "hold = \"P\"");
    let text = text.replace("tap = \"F\", ", "");
    let keymap = keyrx_config::parse(&text).unwrap();
    assert!(telling_keys(&keymap).contains(&key("F")));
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
