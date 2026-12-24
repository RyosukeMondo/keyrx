//! A recording gives the same decisions again, masked or not.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::*;
use keyrx_engine::Decision;
use keyrx_journal::{explain, mask, replay, telling_keys, Kind, Language, Recording, What};
use proptest::prelude::*;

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
fn the_keys_of_a_chord_stay_readable_and_are_told() {
    let text = LAYOUT.replace("Q = \"Quote\"\n", "\"J+Num1\" = \"Escape\"\n");
    let keymap = keyrx_config::parse(&text).unwrap();
    for name in ["J", "Num1"] {
        assert!(telling_keys(&keymap).contains(&key(name)), "{name}");
        let masked = mask(&typed(&[(0, name, true)]), &keymap);
        assert!(masked.to_text().unwrap().contains(&format!("\"{name}\"")));
    }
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
fn decisions(
    recording: &Recording,
    keymap: &std::sync::Arc<keyrx_engine::Keymap>,
) -> Vec<(u64, Decision)> {
    let handled = replay(recording, keymap);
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
        Decision::Layer { .. }
        | Decision::Latched { .. }
        | Decision::Unlatched { .. }
        | Decision::Joins { .. } => Some((at, decision)),
        _ => None,
    });
    kept.collect()
}

/// A layout whose decisions need the hand of hidden keys, and with a chord.
fn hands() -> std::sync::Arc<keyrx_engine::Keymap> {
    let text = LAYOUT.replace("typing = \"ignored\"", "typing = \"other_hand\"");
    let text = text.replace("Q = \"Quote\"\n", "Q = \"Quote\"\n\"J+K\" = \"Escape\"\n");
    let hands = "match = \"*\"\n[keyboard.hands]\nleft = [\"H\"]\nright = [\"D\"]\n";
    let text = text.replace("match = \"*\"\n", hands);
    std::sync::Arc::new(keyrx_config::parse(&text).unwrap())
}

#[test]
fn a_masked_file_tells_the_hand_only_if_a_rule_asks() {
    let recording = typed(&[
        (0, "D", true),
        (9, "G", true),
        (20, "L", true),
        (30, "Mute", true),
    ]);
    let keys = |keymap: &keyrx_engine::Keymap| {
        let text = mask(&recording, keymap).to_text().unwrap();
        let keys = text.lines().skip(1).filter_map(|l| l.split('"').nth(1));
        keys.map(str::to_owned).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(keys(&layout()), "#0 #1 #2 #3");
    assert_eq!(keys(&hands()), "#R0 #L1 #R2 #3");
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
        for keymap in [layout(), hands()] {
            let masked = mask(&recording, &keymap).to_text().unwrap();
            let masked = Recording::from_text(&masked).unwrap();
            prop_assert_eq!(decisions(&masked, &keymap), decisions(&recording, &keymap));
        }
    }

    #[test]
    fn every_key_gets_a_finished_explanation(recording in recording(99)) {
        for keymap in [layout(), hands()] {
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
}

#[test]
fn a_key_whose_hold_types_a_letter_is_a_telling_key() {
    let text = LAYOUT.replace("hold = \"LShift\"", "hold = \"P\"");
    let text = text.replace("tap = \"F\", ", "");
    let keymap = keyrx_config::parse(&text).unwrap();
    assert!(telling_keys(&keymap).contains(&key("F")));
}

#[test]
fn a_hidden_key_keeps_apart_from_keys_hidden_later() {
    let mut masked = mask(&typed(&[(0, "A", true)]), &layout());
    masked.events.extend(typed(&[(9, "B", true)]).events);
    let again = mask(&masked, &layout());
    assert_ne!(again.events[0].what, again.events[1].what);
}
