//! The socket and the profiles, with a loop that runs on a pretend computer.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

#[path = "common/running.rs"]
mod running;

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use keyrx_host::control;
use keyrx_host::protocol::{Answer, Ask, Body, Ended, FaultKind, Inspection, Mode, Reason};
use running::{keys, rules, view, Running};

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

fn now_ms() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    u64::try_from(now.as_millis()).unwrap()
}

const WITH_NOTE: &str = "version = 1\n[[keyboard]]\n[[keyboard.when]]\nlayer = \"nav\"\n\
    [keyboard.when.keys]\nA = { layer = \"nav\" }\n";

#[test]
fn inspect_keeps_the_loaded_rules_and_lines_even_while_paused() {
    let mut r = Running::new();
    assert_eq!(r.ok(Ask::Inspect), Answer::Inspection { live: None });
    r.profile("p.toml", WITH_NOTE);
    let before = now_ms();
    r.keep("p");
    let after = now_ms();
    r.profile("p.toml", "broken");
    let live = view(&mut r, Ask::Inspect);
    assert_eq!(live.profile, "p");
    assert_eq!(live.form, "toml");
    assert_eq!(live.source_file.as_deref(), Some("p.toml"));
    assert_eq!(
        Path::new(&live.path),
        r.folder.path().join("profiles/p.toml")
    );
    assert!((before..=after).contains(&live.loaded_ms));
    assert!(!live.from_backup);
    assert_eq!(live.layers, ["nav"]);
    let place = live.blocks[0].rules[0].place.as_ref().unwrap();
    assert_eq!((place.file.as_str(), place.line), ("p.toml", 6));
    assert_eq!(live.notes[0].place.as_ref(), Some(place));
    let Answer::Rules {
        fingerprint,
        text,
        layers,
        blocks,
    } = r.ok(Ask::Rules)
    else {
        panic!("no rules");
    };
    assert_eq!(live.fingerprint, fingerprint);
    assert_eq!(live.text, text);
    assert_eq!(live.layers, layers);
    assert_eq!(live.blocks, blocks);

    r.ok(Ask::Pause);
    assert_eq!(view(&mut r, Ask::Inspect), live);
    assert_eq!(r.fault(Ask::Rules).kind, FaultKind::NoProfile);
    let paused = r.status();
    assert_eq!(paused.mode, Mode::Paused);
    assert!(paused.running.is_none() && paused.returns.is_none());
}

#[test]
fn preview_reads_edits_without_changing_the_loaded_or_kept_profile() {
    let mut r = Running::new();
    r.profile("p.toml", &rules(r#"A = "B""#));
    r.keep("p");
    let live = view(&mut r, Ask::Inspect);
    let kept = r.folder.path().join("kept.json");
    let original = std::fs::read(&kept).unwrap();
    r.profile("p.toml", WITH_NOTE);
    let before = now_ms();
    let preview = view(
        &mut r,
        Ask::Preview {
            file: "p.toml".into(),
        },
    );
    assert!((before..=now_ms()).contains(&preview.loaded_ms));
    assert_eq!(preview.profile, "p");
    assert_eq!(preview.path, live.path);
    assert_eq!(preview.source_file, live.source_file);
    assert!(!preview.from_backup);
    assert_ne!(preview.fingerprint, live.fingerprint);
    assert_eq!(preview.layers, ["nav"]);
    assert_eq!(preview.notes[0].place.as_ref().unwrap().line, 6);
    assert_eq!(preview.blocks[0].rules[0].place.as_ref().unwrap().line, 6);
    assert_eq!(view(&mut r, Ask::Inspect), live);
    assert!(r.status().trial_seconds_left.is_none());
    assert_eq!(std::fs::read(kept).unwrap(), original);
}

#[test]
fn preview_reports_the_same_problems_as_check() {
    let mut r = Running::new();
    r.profile("bad.toml", "broken");
    for name in ["missing.toml", "bad.toml", "../bad.toml"] {
        let file = name.to_owned();
        let check = r.fault(Ask::Check {
            profile: file.clone(),
        });
        assert_eq!(r.fault(Ask::Preview { file }), check);
    }
    assert_eq!(r.ok(Ask::Inspect), Answer::Inspection { live: None });
}

fn reload(file: &str, live: Option<&Inspection>) -> Ask {
    Ask::Reload {
        recovery: None,
        file: file.into(),
        expected: live.map(|p| p.profile.clone()),
        loaded_ms: live.map(|p| p.loaded_ms),
    }
}

#[test]
fn preview_and_reload_only_read_exact_file_names() {
    let mut r = Running::new();
    r.profile("daily.toml.rhai", "broken");
    r.profile("work.toml", WITH_NOTE);
    for file in [
        "daily.toml",
        "work",
        "./work.toml",
        r"..\work.toml",
        "WORK.toml",
    ] {
        let preview = Ask::Preview { file: file.into() };
        for ask in [preview, reload(file, None)] {
            assert_eq!(r.fault(ask).kind, FaultKind::NoSuchProfile);
        }
    }
    assert_eq!(r.ok(Ask::Inspect), Answer::Inspection { live: None });
    r.profile("daily.toml", WITH_NOTE);
    r.profile("daily.rhai", "broken");
    let file = "daily.toml".to_owned();
    let preview = view(&mut r, Ask::Preview { file: file.clone() });
    assert_eq!(preview.profile, file);
    assert_eq!(r.ok(reload(&file, None)), Answer::Done);
    let live = view(&mut r, Ask::Inspect);
    assert_eq!(live.path, preview.path);
    assert_eq!(
        r.fault(reload("daily.toml.rhai", Some(&live))).kind,
        FaultKind::Busy
    );
    assert_eq!(
        r.fault(reload("daily.rhai", Some(&live))).kind,
        FaultKind::Busy
    );
    assert_eq!(view(&mut r, Ask::Inspect), live);
}

#[test]
fn reload_checks_the_inspected_generation_and_keeps_only_the_new_rules() {
    let mut r = Running::new();
    let file = "p.toml";
    r.profile(file, &rules(r#"A = "B""#));
    assert_eq!(r.ok(reload(file, None)), Answer::Done);
    let first = view(&mut r, Ask::Inspect);
    r.profile(file, WITH_NOTE);
    let mut wrong = first.clone();
    wrong.profile = "other".into();
    for stale in [reload(file, None), reload(file, Some(&wrong))] {
        assert_eq!(r.fault(stale).kind, FaultKind::Busy);
    }
    assert_eq!(view(&mut r, Ask::Inspect), first);
    assert_eq!(r.ok(reload(file, Some(&first))), Answer::Done);
    let second = view(&mut r, Ask::Inspect);
    assert_ne!(second.loaded_ms, first.loaded_ms);
    assert_ne!(second.fingerprint, first.fingerprint);
    assert!(r.status().trial_seconds_left.is_none());
    assert_eq!(r.fault(Ask::Keep).kind, FaultKind::NoTrial);
    assert_eq!(r.fault(reload(file, Some(&first))).kind, FaultKind::Busy);

    r.profile(file, &rules(r#"A = "C""#));
    let mut r = Running::in_folder(r.folder);
    let copy = view(&mut r, Ask::Inspect);
    assert!(copy.from_backup);
    assert_eq!(copy.fingerprint, second.fingerprint);
    assert_eq!(copy.source_file.as_deref(), Some(file));
    r.profile("other.toml", WITH_NOTE);
    assert_eq!(
        r.fault(reload("other.toml", Some(&copy))).kind,
        FaultKind::Busy
    );
    assert_eq!(r.ok(reload(file, Some(&copy))), Answer::Done);
    assert!(!view(&mut r, Ask::Inspect).from_backup);
    assert!(r.status().notes.is_empty());
}

#[test]
fn a_backup_never_switches_to_a_script_with_the_same_name() {
    let mut r = Running::new();
    r.profile("daily.toml", &rules(r#"A = "B""#));
    r.keep("daily");
    let folder = r.folder.path().join("profiles");
    std::fs::rename(folder.join("daily.toml"), folder.join("saved")).unwrap();
    let script = r#"device_start("*"); map("A", "VK_C"); device_end();"#;
    r.profile("daily.rhai", script);
    let mut r = Running::in_folder(r.folder);
    let copy = view(&mut r, Ask::Inspect);
    assert!(copy.from_backup);
    assert_eq!(copy.source_file.as_deref(), Some("daily.toml"));
    assert!(matches!(
        r.status().reasons.first(),
        Some(Reason::KeptUnusable { because, .. })
            if matches!(**because, Reason::NoSuchProfile { .. })
    ));
    let wrong = reload("daily.rhai", Some(&copy));
    assert_eq!(r.fault(wrong).kind, FaultKind::Busy);
    assert_eq!(view(&mut r, Ask::Inspect), copy);
    r.profile("daily.toml", WITH_NOTE);
    assert_eq!(r.ok(reload("daily.toml", Some(&copy))), Answer::Done);
    assert_eq!(view(&mut r, Ask::Inspect).profile, "daily.toml");
}

#[test]
fn a_failed_write_reports_that_reload_already_applied() {
    let mut r = Running::new();
    std::fs::create_dir(r.folder.path().join("kept.json")).unwrap();
    r.profile("p.toml", WITH_NOTE);
    let fault = r.fault(reload("p.toml", None));
    assert_eq!(fault.kind, FaultKind::Files);
    assert!(matches!(fault.reason, Some(Reason::CannotKeep { .. })));
    assert!(fault.message.starts_with("reload applied, but "));
    assert_eq!(view(&mut r, Ask::Inspect).profile, "p");
    assert!(r.status().trial_seconds_left.is_none());
}

#[test]
fn only_a_matching_file_supplies_original_lines_on_restart() {
    let mut r = Running::new();
    r.profile("p.toml", WITH_NOTE);
    r.keep("p");
    r.profile("p.toml", &format!("# moved\n{WITH_NOTE}"));
    let mut r = Running::in_folder(r.folder);
    let same = view(&mut r, Ask::Inspect);
    assert!(!same.from_backup);
    assert_eq!(same.blocks[0].rules[0].place.as_ref().unwrap().line, 7);

    for changed in [rules(r#"A = "C""#), "broken".into()] {
        r.profile("p.toml", &changed);
        r = Running::in_folder(r.folder);
        let copy = view(&mut r, Ask::Inspect);
        assert!(copy.from_backup);
        assert_eq!(Path::new(&copy.path), r.folder.path().join("kept.json"));
        assert_eq!(copy.fingerprint, same.fingerprint);
        assert_eq!(copy.text, same.text);
        assert_eq!(copy.blocks[0].rules[0].place, None);
        assert_eq!(copy.notes[0].place, None);
    }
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
            Answer::Why { now, .. } => (now.cards, now.places),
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
