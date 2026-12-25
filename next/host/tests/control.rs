//! The socket and the profiles, with a loop that runs on a pretend computer.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

#[path = "common/running.rs"]
mod running;

use std::time::{Duration, Instant};

use keyrx_host::control;
use keyrx_host::protocol::{Answer, Ask, Body, Ended, FaultKind, Mode};
use running::{keys, rules, Running};

#[test]
fn a_bad_file_never_replaces_a_good_profile() {
    let mut r = Running::new();
    r.profile("good.toml", &rules(r#"A = "B""#));
    r.profile("bad.toml", &rules("A = \"Escpae\"\nB = 7"));
    r.keep("good");
    let bad = || Ask::Use {
        profile: "bad".into(),
    };
    let fault = r.fault(bad());
    assert_eq!(fault.kind, FaultKind::BadProfile);
    let place = |at: usize| fault.problems[at].place.clone().unwrap();
    assert_eq!((place(0).file.as_str(), place(0).line), ("bad.toml", 5));
    assert_eq!(place(1).line, 6);
    assert!(fault.problems[0].message.contains("Escape"));
    let status = r.status();
    assert_eq!(status.profile.as_deref(), Some("good"));
    assert_eq!(status.trial_seconds_left, None);
    assert_eq!(r.tap("A"), keys(&["B"]));
    // Nor does one that takes too long, or one that is not there.
    r.profile("long.slow", &rules(r#"A = "C""#));
    let start = Instant::now();
    let profile = "long".to_owned();
    let fault = r.fault(Ask::Use { profile });
    assert!(fault.message.contains("0.2 s"), "{fault:?}");
    assert!(start.elapsed() < Duration::from_millis(500));
    let fault = r.fault(bad());
    assert_eq!(fault.kind, FaultKind::Busy, "one at a time");
    assert_eq!(r.tap("A"), keys(&["B"]), "typing goes on meanwhile");
    let profile = "../good".to_owned();
    let fault = r.fault(Ask::Use { profile });
    assert_eq!(fault.kind, FaultKind::NoSuchProfile);
}

#[test]
fn a_trial_tells_the_program_that_asked() {
    let mut r = Running::new();
    r.profile("p.toml", &rules(r#"A = "B""#));
    let Answer::Trial { seconds, .. } = r.try_out("p") else {
        panic!("no trial");
    };
    assert!((seconds - 0.3).abs() < 1e-9);
    assert!(r.status().trial_seconds_left.unwrap() <= 0.3);
    let ended = r.client.hear(Some(Duration::from_secs(2))).unwrap().body;
    let (profile, kept, because) = ("p".to_owned(), false, Ended::Time);
    assert_eq!(
        ended,
        Body::Ok(Answer::TrialEnded {
            profile,
            kept,
            because
        })
    );
    assert_eq!(r.status().mode, Mode::NoProfile);
    assert_eq!(r.fault(Ask::Keep).kind, FaultKind::NoTrial);
    assert_eq!(r.fault(Ask::Back).kind, FaultKind::NoTrial);
}

#[test]
fn closing_the_connection_ends_the_trial_at_once() {
    let mut r = Running::new();
    r.profile("p.toml", &rules(r#"A = "B""#));
    let mut other = r.other_client();
    let profile = "p".to_owned();
    other.ask(Ask::Use { profile }).unwrap();
    assert_eq!(r.status().mode, Mode::Remapping);
    drop(other);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(r.status().mode, Mode::NoProfile, "long before the limit");
}

#[test]
fn a_start_uses_what_was_kept_not_what_the_file_says_now() {
    let mut r = Running::new();
    r.profile("p.toml", &rules(r#"A = "B""#));
    r.keep("p");
    r.profile("p.toml", &rules("# only a remark\nA = \"B\""));
    let (folder, client) = (r.folder, r.client);
    drop(client);
    let mut r = Running::in_folder(folder);
    assert_eq!(r.status().notes, Vec::<String>::new(), "it means the same");
    for changed in [rules(r#"A = "C""#), "nonsense".into()] {
        r.profile("p.toml", &changed);
        r = Running::in_folder(r.folder);
        let status = r.status();
        assert_eq!(status.profile.as_deref(), Some("p"));
        assert!(status.notes[0].contains("the kept version is in use"));
        assert_eq!(r.tap("A"), keys(&["B"]));
    }
    std::fs::write(r.folder.path().join("kept.json"), "{").unwrap();
    let mut r = Running::in_folder(r.folder);
    assert_eq!(r.status().mode, Mode::NoProfile);
    assert!(r.status().notes[0].contains("damaged"));
}

#[test]
fn profiles_are_listed_with_their_form() {
    let mut r = Running::new();
    for file in ["b.toml", "a.toml", "a.slow", "notes.txt", ".toml"] {
        r.profile(file, &rules(r#"A = "B""#));
    }
    r.keep("b");
    let Answer::Profiles { profiles } = r.ok(Ask::Profiles) else {
        panic!("no list");
    };
    let listed: Vec<_> = profiles
        .iter()
        .map(|p| (p.name.as_str(), p.form.as_str(), p.in_use))
        .collect();
    let expected = [
        ("a.slow", "slow", false),
        ("a.toml", "toml", false),
        ("b", "toml", true),
    ];
    assert_eq!(listed, expected);
    let fault = r.fault(Ask::Check {
        profile: "a".into(),
    });
    assert_eq!(fault.kind, FaultKind::NoSuchProfile, "there are two");
    let profile = "b".to_owned();
    assert!(matches!(
        r.ok(Ask::Check { profile }),
        Answer::Checked { rules: 1, .. }
    ));
}

#[test]
fn why_names_the_line_and_hides_the_other_keys() {
    let mut r = Running::new();
    let space = r#"Space = { tap = "Space", hold = "LCtrl", after = 200 }"#;
    r.profile("p.toml", &rules(space));
    r.keep("p");
    r.record();
    r.tap("Space");
    r.tap("Q");
    let mut why = |all_keys| {
        let japanese = false;
        match r.ok(Ask::Why { all_keys, japanese }) {
            Answer::Why { cards, places, .. } => (cards, places),
            other => panic!("{other:?}"),
        }
    };
    let (cards, places) = why(false);
    assert_eq!(cards[0]["kind"], "tap");
    let place = places[0].clone().unwrap();
    assert_eq!((place.file.as_str(), place.line), ("p.toml", 5));
    assert_eq!(cards[1]["kind"], "hidden");
    assert!(!cards[1].to_string().contains('Q'));
    assert_eq!(why(true).0[1]["key"], "Q");
}

#[test]
fn a_second_service_does_not_take_the_socket_but_a_dead_one_leaves_it() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("run/socket");
    let first = control::open(&path).unwrap();
    assert!(control::open(&path).unwrap_err().contains("another"));
    drop(first);
    assert!(path.exists());
    control::open(&path).unwrap();
}
