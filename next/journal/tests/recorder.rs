//! What the recorder keeps, and that it forgets.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use common::*;
use keyrx_engine::{Engine, Silent};
use keyrx_journal::{Event, InputMethod, Recorder, Recording, Reveals, What};
use proptest::prelude::*;

fn recorder(most: usize, age: u64) -> Recorder {
    let mut engine = Engine::new(layout());
    engine.attach(vec!["USB Keyboard".into()]);
    let mut recorder = Recorder::default();
    recorder.start(&engine, most, age);
    recorder
}

#[test]
fn the_recorder_is_off_at_first_and_forgets() {
    let event = |ms: u64| event(ms * 1000, key("A"), ms.is_multiple_of(2));
    let count = |r: &Recorder| r.take(Reveals::AllKeys).events.len();
    let mut off = Recorder::default();
    off.see(event(0));
    assert_eq!(count(&off), 0);
    let mut recorder = recorder(4, 1_000_000);
    (2..=7).for_each(|ms| recorder.see(event(ms)));
    assert_eq!(count(&recorder), 4);
    recorder.passes(1_005_000);
    // The release at 5 ms is still there but begins with its key down.
    assert_eq!(count(&recorder), 2);
    recorder.forget();
    assert_eq!(count(&recorder), 0);
    recorder.see(event(2_000));
    assert_eq!(count(&recorder), 1);
    recorder.stop();
    recorder.see(event(2_002));
    assert_eq!(count(&recorder), 0);
}

#[test]
fn a_recording_begins_with_what_was_switched_on_before() {
    let mut keys = LAYOUT.replace("Q = \"Quote\"", "Q = { toggle = \"nav\" }");
    keys.push_str("[[keyboard.when]]\nlanguage = \"ja\"\n[keyboard.when.keys]\nK = \"Up\"\n");
    let keymap = Arc::new(keyrx_config::parse(&keys).unwrap());
    let mut engine = Engine::new(Arc::clone(&keymap));
    engine.attach(vec!["USB Keyboard".into()]);
    let mut recorder = Recorder::default();
    recorder.start(&engine, 2, 1_000_000);
    recorder.see(event(0, key("Q"), true));
    recorder.see(Event {
        at: 5,
        what: What::InputMethod(InputMethod {
            on: true,
            language: "ja-JP".into(),
        }),
    });
    recorder.see(event(10, key("Q"), false));
    for name in ["H", "K"] {
        recorder.see(event(20, key(name), true));
        recorder.see(event(30, key(name), false));
        let text = recorder.take(Reveals::DecidingKeys).to_text().unwrap();
        assert!(
            text.contains("[\"nav\"]") && text.contains("ja-JP"),
            "{text}"
        );
        let recording = recorder.take(Reveals::AllKeys);
        let sent = if name == "H" { "Left" } else { "Up" };
        assert_eq!(cards(&recording, &keymap)[0].sent, [sent]);
    }
}

#[test]
fn a_stuck_key_does_not_make_the_recording_empty() {
    let mut recorder = recorder(4, 1_000_000);
    recorder.see(event(0, key("Space"), true));
    for ms in 1..9 {
        recorder.see(event(ms * 1000, key("A"), ms.is_multiple_of(2)));
    }
    let recording = recorder.take(Reveals::AllKeys);
    // Without the first of the four, a release whose press is forgotten.
    assert_eq!(recording.events.len(), 3);
    assert!(recording.start.in_the_middle);
}

#[test]
fn the_end_of_a_forgotten_key_is_forgotten_too() {
    let mut recorder = recorder(9, 1_000_000);
    recorder.see(event(0, key("Z"), true));
    recorder.forget();
    recorder.see(event(10, key("Z"), false));
    assert_eq!(recorder.take(Reveals::AllKeys).events, []);
}

#[test]
fn a_release_stamped_before_the_timer_is_recorded_as_the_engine_saw_it() {
    let mut recorder = recorder(9, 1_000_000);
    recorder.see(event(0, key("F"), true));
    recorder.passes(200_000);
    recorder.see(event(199_900, key("F"), false));
    let recording = recorder.take(Reveals::AllKeys);
    assert_eq!(
        cards(&recording, &layout())[0].kind,
        keyrx_journal::Kind::Hold
    );
}

#[test]
fn time_that_goes_back_is_recorded_like_the_engine_saw_it() {
    let mut recorder = recorder(9, 1_000_000);
    recorder.see(event(500, key("A"), true));
    recorder.see(event(400, key("A"), false));
    let recording = recorder.take(Reveals::AllKeys);
    assert_eq!(recording.events[1].at, 0);
    let text = recording.to_text().unwrap();
    assert_eq!(Recording::from_text(&text).unwrap(), recording);
}

/// What the computer gets from each of `events` from number `first` on.
/// What still ends before that one is not part of it.
fn live(events: &[Event], first: usize) -> Vec<Vec<keyrx_engine::Emit>> {
    let mut engine = Engine::new(layout());
    engine.attach(vec!["k".into()]);
    let mut all = Vec::new();
    for (index, event) in events.iter().enumerate() {
        let mut sent = Vec::new();
        if index == first {
            engine.advance(event.at, &mut Vec::new(), &mut Silent);
        }
        event.apply(&mut engine, &mut sent, &mut Silent);
        if index >= first {
            all.push(sent);
        }
    }
    all
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    #[test]
    fn a_recording_of_the_end_types_the_end(recording in recording(3), most in 1usize..60) {
        let mut recorder = recorder(most, 2_000_000);
        recording.events.iter().for_each(|e| recorder.see(e.clone()));
        let taken = recorder.take(Reveals::AllKeys);
        if taken.start.in_the_middle {
            return Ok(());
        }
        let mut again = taken.engine(&layout());
        let again: Vec<_> = taken.events.iter().map(|event| {
            let mut sent = Vec::new();
            event.apply(&mut again, &mut sent, &mut Silent);
            sent
        }).collect();
        let live = live(&recording.events, recording.events.len() - again.len());
        prop_assert_eq!(again, live);
    }
}

#[test]
fn a_layer_held_at_the_start_does_not_stay_on() {
    let mut recorder = recorder(5, 1_000_000);
    recorder.see(event(0, key("W"), true));
    recorder.see(event(1, key("Space"), true));
    recorder.see(event(300_000, key("Space"), false));
    for ms in [400, 500, 600, 700] {
        recorder.see(event(ms * 1000, key("H"), ms % 200 == 0));
    }
    let recording = recorder.take(Reveals::AllKeys);
    assert!(recording.start.in_the_middle);
    assert!(cards(&recording, &layout()).iter().all(|c| c.sent == ["H"]));
}

#[test]
fn a_recording_does_not_begin_in_the_middle_of_a_word() {
    let text = LAYOUT.replace("typing = \"ignored\"", "pause = 150");
    let keymap = Arc::new(keyrx_config::parse(&text).unwrap());
    let mut engine = Engine::new(Arc::clone(&keymap));
    engine.attach(vec!["USB Keyboard".into()]);
    let mut recorder = Recorder::default();
    recorder.start(&engine, 4, 1_000_000);
    for (ms, name) in [(0, "A"), (100, "F"), (1000, "F")] {
        recorder.see(event(ms * 1000, key(name), true));
        recorder.see(event((ms + 20) * 1000, key(name), false));
    }
    // A is forgotten, so nobody could say why the first F was a tap at once.
    let recording = recorder.take(Reveals::AllKeys);
    assert_eq!(recording.events.len(), 2);
    assert!(!recording.start.in_the_middle);
    assert!(cards(&recording, &keymap)[0]
        .because
        .starts_with("Tap: released"));
}
