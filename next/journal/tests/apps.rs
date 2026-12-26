//! Which application was in front: replayed, explained, and private.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use common::*;
use keyrx_engine::{Engine, Keymap};
use keyrx_journal::{explain, mask, replay, Event, Language, Recorder, Recording, Reveals, What};
use proptest::prelude::*;

fn keymap() -> Arc<Keymap> {
    let rules = "[[keyboard.when]]\napp = [\"code*\", \"!*secret*\"]\n[keyboard.when.keys]\n\
                 H = \"Up\"\nK = { layer = \"nav\" }\nCapsLock = { once = \"LAlt\" }\n\
                 [[keyboard.when]]\napp = \"!code*\"\n[keyboard.when.keys]\n\
                 Q = { layer = \"nav\" }\n";
    Arc::new(keyrx_config::parse(&format!("{LAYOUT}{rules}")).unwrap())
}

fn front(at: u64, names: &[&str]) -> Event {
    let names = names.iter().map(|&n| n.into()).collect();
    Event {
        at,
        what: What::App(Some(names)),
    }
}

/// From now on it is unknown.
fn unknown(at: u64) -> Event {
    let what = What::App(None);
    Event { at, what }
}

/// After the last one: unknown.
const APPS: [&[&str]; 5] = [
    &[],
    &["bank.exe", "My account 4711"],
    &["Code.exe", "main.rs"],
    &["code", "secret.txt"],
    &["code", "other.rs"],
];

/// `recording` with applications coming to the front between its keys.
fn with_apps(mut recording: Recording, apps: &[(usize, usize)]) -> Recording {
    for &(before, app) in apps {
        let at = before % (recording.events.len() + 1);
        let time = recording.events.get(at).or(recording.events.last());
        let time = time.map_or(0, |e| e.at);
        let event = APPS
            .get(app)
            .map_or_else(|| unknown(time), |names| front(time, names));
        recording.events.insert(at, event);
    }
    recording
}

#[test]
fn the_card_names_the_application() {
    let keymap = keymap();
    let mut recording = typed(&[(1, "H", true), (2, "H", false)]);
    let texts = |recording: &Recording, language| {
        let cards = explain(recording, &replay(recording, &keymap), &keymap, language);
        format!("{:?}", cards[0]).replace("\\\"", "\"")
    };
    let skipped = texts(&recording, Language::English);
    assert!(skipped.contains("— application not known\""), "{skipped}");
    let skipped = texts(&recording, Language::Japanese);
    assert!(
        skipped.contains("前面のアプリが不明だったため"),
        "{skipped}"
    );
    recording.start.app = Some(Vec::new());
    let skipped = texts(&recording, Language::English);
    assert!(skipped.contains("application not \"code*\""), "{skipped}");
    recording.start.app = Some(vec!["Code.exe".into()]);
    let used = texts(&recording, Language::English);
    assert!(
        used.contains("(application \"code*\", application not \"*secret*\")"),
        "{used}"
    );
    let used = texts(&recording, Language::Japanese);
    assert!(used.contains("前面のアプリが「code*」"), "{used}");
    recording.start.app = Some(vec!["Code.exe".into(), "top secret".into()]);
    let skipped = texts(&recording, Language::English);
    assert!(skipped.contains("— application \"*secret*\""), "{skipped}");
}

#[test]
fn a_masked_file_does_not_name_applications() {
    let mut recording = typed(&[(9, "H", true)]);
    recording.start.app = Some(vec!["bank.exe".into(), "My account 4711".into()]);
    let apps = [APPS[2], APPS[4], APPS[1], &["chat"], APPS[3]];
    let apps = (1..).zip(apps).map(|(at, names)| front(at, names));
    recording.events.splice(0..0, apps);
    let masked = mask(&recording, &keymap());
    assert_eq!(
        masked.start.app,
        Some(Vec::new()),
        "known, and none asked for"
    );
    // Going on to a file of the same kind, or between two that no rule asks
    // for, is not told.
    let events = &masked.events[..masked.events.len() - 1];
    let expected = [
        front(1, &["code*"]),
        front(3, &[]),
        front(5, &["*secret*", "code*"]),
    ];
    assert_eq!(events, expected);
    let again = mask(&masked, &keymap());
    assert_eq!(again.events, masked.events);
    // Whether it is known decides, too, but only where a rule asks.
    recording.events.insert(0, unknown(0));
    assert_eq!(mask(&recording, &keymap()).events[0], unknown(0));
    let silent = mask(&recording, &Arc::new(Keymap::default()));
    assert_eq!(silent.start.app, None);
    let apps = silent.events.iter();
    assert_eq!(apps.filter(|e| matches!(e.what, What::App(_))).count(), 0);
}

#[test]
fn a_recording_begins_with_the_application_in_front() {
    let mut engine = Engine::new(keymap());
    engine.attach(vec!["USB Keyboard".into()]);
    let mut recorder = Recorder::default();
    recorder.start(&engine, 2, 1_000_000);
    recorder.see(front(0, &["code", "main.rs"]));
    recorder.see(event(10, key("H"), true));
    recorder.see(event(20, key("H"), false));
    let recording = recorder.take(Reveals::AllKeys);
    assert_eq!(
        recording.start.app,
        Some(vec!["code".into(), "main.rs".into()])
    );
    assert_eq!(cards(&recording, &keymap())[0].sent, ["Up"]);
    let masked = recorder.take(Reveals::DecidingKeys);
    assert_eq!(masked.start.app, Some(vec!["code*".into()]));
}

#[test]
fn a_file_of_another_version_is_refused_with_a_reason() {
    let good = typed(&[(0, "A", true)]).to_text().unwrap();
    let old = "{\"keyrx_recording\":2,\"masked\":true,\"keyboards\":[[\"*\"]]}\n";
    let new = good.replace("\"keyrx_recording\":3", "\"keyrx_recording\":4");
    for (text, says) in [
        (old, "made by an older version"),
        (&*new, "made by a newer version"),
    ] {
        let error = Recording::from_text(text).unwrap_err();
        assert_eq!(error.line, 1);
        assert!(error.message.starts_with(says), "{error}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    /// A file reads back the same, and a masked one leads to the same decisions.
    #[test]
    fn hiding_the_application_changes_no_decision(
        recording in recording(99),
        apps in prop::collection::vec((0usize..90, 0..=APPS.len()), 0..12),
    ) {
        let recording = with_apps(recording, &apps);
        let text = recording.to_text().unwrap();
        prop_assert_eq!(&Recording::from_text(&text).unwrap(), &recording);
        let keymap = keymap();
        let masked = mask(&recording, &keymap);
        let text = masked.to_text().unwrap();
        for name in ["bank", "account", "main.rs", "Code.exe"] {
            prop_assert!(!text.contains(name), "{}", text);
        }
        prop_assert_eq!(decisions(&masked, &keymap), decisions(&recording, &keymap));
    }
}
