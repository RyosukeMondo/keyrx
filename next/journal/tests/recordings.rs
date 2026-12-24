//! A recording gives the same decisions again, masked or not.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::Arc;

use keyrx_engine::{Decision, Key, Keymap, KEY_NAMES};
use keyrx_journal::{
    explain, mask, replay, replay_until, telling_keys, Event, Kind, Language, Recorder, Recording,
    Reveals,
};
use proptest::prelude::*;

const LAYOUT: &str = r#"version = 1
[[keyboard]]
match = "*"
[keyboard.keys]
Space = { tap = "Space", hold_layer = "nav" }
CapsLock = { tap = "Escape", hold = "LCtrl" }
F = { tap = "F", hold = "LShift", typing = "ignored" }
RShift = { once = "RShift", within = 900 }
Q = "Quote"
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
H = "Left"
Q = "LShift"
"#;

fn layout() -> Arc<Keymap> {
    Arc::new(keyrx_config::parse(LAYOUT).unwrap())
}

fn key(name: &str) -> Key {
    Key::from_name(name).unwrap()
}

/// `(ms, key, press)`
fn typed(events: &[(u64, &str, bool)]) -> Recording {
    let events = events.iter().map(|&(ms, name, press)| Event {
        at: ms * 1000,
        keyboard: 0,
        key: key(name),
        press,
    });
    Recording {
        keyboards: vec![vec!["USB Keyboard".into()]],
        events: events.collect(),
        masked: false,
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
    // F is Shift when held, so it stays readable; the user is told.
    assert_eq!(telling_keys(&layout()), [key("F"), key("Q")]);
}

#[test]
fn the_recorder_is_off_at_first_and_forgets() {
    let event = |ms: u64| Event {
        at: ms * 1000,
        keyboard: 0,
        key: key("A"),
        press: ms.is_multiple_of(2),
    };
    let count = |r: &Recorder| r.take(&layout(), Reveals::AllKeys).events.len();
    let mut recorder = Recorder::default();
    recorder.attach(vec!["USB Keyboard".into()]);
    recorder.see(event(0));
    assert_eq!(count(&recorder), 0);
    recorder.start(3, 1_000_000);
    (1..=5).for_each(|ms| recorder.see(event(ms)));
    assert_eq!(count(&recorder), 3);
    recorder.passes(1_004_000);
    assert_eq!(count(&recorder), 2);
    recorder.forget();
    assert_eq!(count(&recorder), 0);
    recorder.see(event(2_000));
    assert_eq!(count(&recorder), 1);
    recorder.stop();
    recorder.see(event(2_001));
    assert_eq!(count(&recorder), 0);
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
}

fn recording() -> impl Strategy<Value = Recording> {
    let used = ["Space", "CapsLock", "F", "RShift", "H", "Q", "LShift"];
    let key = prop_oneof![
        prop::sample::select(used.to_vec()).prop_map(key),
        prop::sample::select(KEY_NAMES).prop_map(|(id, _)| Key(id)),
    ];
    prop::collection::vec((0u64..250_000, key), 0..80).prop_map(|presses| {
        let (mut now, mut down, mut events) = (0, Vec::new(), Vec::new());
        for (wait, key) in presses {
            now += wait;
            let at = down.iter().position(|k| *k == key);
            match at {
                Some(at) => drop(down.remove(at)),
                None => down.push(key),
            }
            events.push(Event {
                at: now,
                keyboard: 0,
                key,
                press: at.is_none(),
            });
        }
        Recording {
            keyboards: vec![vec!["k".into()]],
            events,
            masked: false,
        }
    })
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
    fn a_file_reads_back_the_same(recording in recording()) {
        let text = recording.to_text().unwrap();
        prop_assert_eq!(Recording::from_text(&text).unwrap(), recording);
    }

    #[test]
    fn masking_changes_no_decision(recording in recording()) {
        let masked = mask(&recording, &layout());
        let text = masked.to_text().unwrap();
        prop_assert_eq!(decisions(&Recording::from_text(&text).unwrap()), decisions(&recording));
    }

    #[test]
    fn every_key_gets_a_finished_explanation(recording in recording()) {
        let keymap = layout();
        let cards = explain(&recording, &replay(&recording, &keymap), &keymap, Language::English);
        let presses = recording.events.iter().filter(|e| e.press).count();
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
