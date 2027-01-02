//! What the app asks on the socket: ids of rules, news, plain keys.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

#[path = "common/running.rs"]
mod running;

use std::time::{Duration, Instant};

use keyrx_host::load::{Loader, ProfileFiles};
use keyrx_host::orders::Order;
use keyrx_host::protocol::{Answer, Ask, Body, FaultKind, Inspection, Mode, Presence};
use running::{keys, rules, view, Running};

#[test]
fn only_identical_rules_can_supply_the_source_of_an_old_backup() {
    let mut r = Running::new();
    r.profile("work.toml", &rules(r#"A = "B""#));
    r.keep("work");
    let live = view(&mut r, Ask::Inspect);
    let old = serde_json::json!({ "profile": "work", "plain": live.text });
    std::fs::write(r.folder.path().join("kept.json"), old.to_string()).unwrap();
    let mut r = Running::in_folder(r.folder);
    let same = view(&mut r, Ask::Inspect);
    assert!(!same.from_backup);
    assert_eq!(same.source_file.as_deref(), Some("work.toml"));

    r.profile("work.toml", &rules(r#"A = "C""#));
    let mut r = Running::in_folder(r.folder);
    let copy = view(&mut r, Ask::Inspect);
    assert!(copy.from_backup);
    assert_eq!(copy.source_file, None);
    assert_eq!(copy.fingerprint, live.fingerprint);
    let reload = Ask::Reload {
        recovery: None,
        file: "work.toml".into(),
        expected: Some(copy.profile),
        loaded_ms: Some(copy.loaded_ms),
    };
    assert_eq!(r.fault(reload).kind, FaultKind::Busy);
    assert_eq!(r.ok(Ask::PlainKeys { on: true }), Answer::Done);
    assert_eq!(r.status().mode, Mode::PlainKeys);
    assert_eq!(r.ok(Ask::PlainKeys { on: false }), Answer::Done);
    assert_eq!(r.status().mode, Mode::Remapping);
}

#[test]
fn a_key_trial_belongs_to_one_connection_and_one_load() {
    let mut r = Running::new();
    r.profile("work.toml", &rules(r#"A = "B""#));
    r.keep("work");
    let first = view(&mut r, Ask::Inspect);
    let request = |view: &Inspection| Ask::TryKeys {
        expected: view.profile.clone(),
        loaded_ms: view.loaded_ms,
    };
    for session in [Presence::Unknown, Presence::Away] {
        r.desk.give(Order::Session(session));
        assert_eq!(r.fault(request(&first)).kind, FaultKind::Busy);
    }
    r.desk.give(Order::Session(Presence::Present));
    r.keep("work");
    let current = view(&mut r, Ask::Inspect);
    let wrong = Ask::TryKeys {
        expected: "other".into(),
        loaded_ms: current.loaded_ms,
    };
    for stale in [wrong, request(&first)] {
        assert_eq!(r.fault(stale).kind, FaultKind::Busy);
        assert_eq!(r.status().mode, Mode::Remapping);
    }
    let mut other = r.other_client();
    let reply = other.ask(request(&current)).unwrap();
    assert_eq!(reply.body, Body::Ok(Answer::Done));
    assert_eq!(r.fault(request(&current)).kind, FaultKind::Busy);
    r.ok(Ask::PlainKeys { on: false });
    assert_eq!(r.status().mode, Mode::PlainKeys);
    assert_eq!(
        other.ask(request(&current)).unwrap().body,
        Body::Ok(Answer::Done)
    );
    // A competing client can replace this profile in between renewals.
    r.keep("work");
    assert!(matches!(
        other.ask(request(&current)).unwrap().body,
        Body::Error(_)
    ));
    let reply = other.ask(Ask::PlainKeys { on: false }).unwrap();
    assert_eq!(reply.body, Body::Ok(Answer::Done));
    assert_eq!(r.status().mode, Mode::Remapping);
}

#[test]
fn ids_of_rules_are_the_same_everywhere() {
    let mut r = Running::new();
    assert_eq!(r.fault(Ask::Rules).kind, FaultKind::NoProfile);
    let first = "[[keyboard]]\nmatch = \"other\"\n[keyboard.keys]\nQ = \"Z\"\n";
    let text = rules(
        "A = \"B\"\nSpace = { tap = \"Space\", hold_layer = \"nav\", after = 200 }\n\
         [[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nA = \"Left\"",
    );
    r.profile(
        "p.toml",
        &text.replace("[[keyboard]]", &format!("{first}[[keyboard]]")),
    );
    r.keep("p");
    let Answer::Rules {
        fingerprint,
        layers,
        text,
        blocks,
    } = r.ok(Ask::Rules)
    else {
        panic!("no rules");
    };
    assert_eq!(layers, ["nav"]);
    let patterns: Vec<_> = blocks.iter().map(|b| b.pattern.as_str()).collect();
    assert_eq!(patterns, ["other", "*"]);
    // The text means the same, with the same ids.
    let again = ProfileFiles::in_this_process().read_plain(&text).unwrap();
    assert_eq!(again.fingerprint, fingerprint);
    for (block, of_text) in blocks.iter().zip(&again.keymap.blocks) {
        let names = |rule: &keyrx_engine::Rule| -> Vec<_> {
            rule.keys().map(|k| k.name().unwrap().to_owned()).collect()
        };
        let of_text: Vec<_> = of_text.rules().iter().map(names).collect();
        let keys: Vec<_> = block.rules.iter().map(|r| r.keys.clone()).collect();
        assert_eq!(keys, of_text);
    }
    assert_eq!(r.status().running.unwrap().fingerprint, fingerprint);

    r.record();
    r.press("Space", true);
    std::thread::sleep(Duration::from_millis(250));
    r.tap("A");
    r.press("Space", false);
    let (all_keys, japanese) = (true, true);
    let Answer::Why { now, before } = r.ok(Ask::Why { all_keys, japanese }) else {
        panic!("no why");
    };
    assert_eq!(before, []);
    let (cards, places, rules, facts) = (now.cards, now.places, now.rules, now.facts);
    let of_why = now.fingerprint;
    assert_eq!((of_why, cards.len()), (fingerprint, 2));
    for (at, key) in ["Space", "A"].into_iter().enumerate() {
        let id = rules[at].unwrap();
        let rule = &blocks[id.block].rules[id.rule as usize];
        assert_eq!((id.block, rule.keys[0].as_str()), (1, key));
        assert_eq!(rule.place, places[at]);
        let matched = facts[at].iter().find(|f| f["what"] == "matched").unwrap();
        assert_eq!(matched["rule"], serde_json::to_value(id).unwrap());
    }
    let what = |at: usize| -> Vec<_> {
        let words = facts[at].iter().map(|f| f["what"].as_str().unwrap());
        words.collect()
    };
    assert_eq!(
        what(0),
        [
            "input",
            "matched",
            "decided",
            "layer",
            "input",
            "released_as_pressed",
            "layer"
        ]
    );
    assert_eq!(facts[0][2]["outcome"], "hold");
    assert_eq!(facts[0][2]["why"], "time_up");
    assert_eq!(facts[0][3]["layer"], "nav");
    assert!(what(1).ends_with(&["sent"]));
}

/// Programs that asked one thing and stay for ever take all places.
#[test]
fn with_too_many_programs_the_user_can_still_pause_and_resume() {
    let mut r = Running::new();
    r.profile("p.toml", &rules(r#"A = "B""#));
    r.keep("p");
    let mut others: Vec<_> = (0..7).map(|_| r.other_client()).collect();
    for other in &mut others {
        other.ask(Ask::Status).unwrap();
    }
    let mut spare = r.other_client();
    let body = spare.ask(Ask::Devices).unwrap().body;
    let Body::Error(fault) = body else {
        panic!("{body:?}")
    };
    assert_eq!(fault.kind, FaultKind::Busy);
    assert!(fault.message.contains("too many"), "{fault:?}");
    let on = true;
    let japanese = false;
    let record = spare.ask(Ask::Record { on, japanese }).unwrap().body;
    assert!(matches!(record, Body::Error(_)), "{record:?}");
    // That one stays, too, and more come all the time.
    let _more: Vec<_> = (0..5).map(|_| r.other_client()).collect();
    for (ask, mode) in [(Ask::Pause, Mode::Paused), (Ask::Resume, Mode::Remapping)] {
        let start = Instant::now();
        let done = r.other_client().ask(ask).unwrap().body;
        assert_eq!(done, Body::Ok(Answer::Done));
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(r.status().mode, mode);
    }
    assert!(spare.ask(Ask::Status).is_err(), "it had its time");
    drop(others.pop());
    std::thread::sleep(Duration::from_millis(100));
    let body = r.other_client().ask(Ask::Devices).unwrap().body;
    assert!(matches!(body, Body::Ok(_)), "{body:?}");
}

#[test]
fn only_the_connection_that_records_reads_and_its_end_forgets() {
    let mut r = Running::new();
    r.profile("p.toml", &rules(r#"A = "B""#));
    r.keep("p");
    r.record();
    r.tap("A");
    let (all_keys, japanese, confirmed) = (true, false, true);
    let why = || Ask::Why { all_keys, japanese };
    assert!(matches!(r.ok(why()), Answer::Why { .. }));
    let mut other = r.other_client();
    let save = Ask::Save {
        all_keys,
        confirmed,
    };
    for ask in [why(), save] {
        let body = other.ask(ask).unwrap().body;
        let Body::Error(fault) = body else {
            panic!("{body:?}")
        };
        assert_eq!(fault.kind, FaultKind::NotRecording);
    }
    // Who records is this test.
    let me = format!("({})", std::process::id());
    let status = r.status();
    assert!(status.recording_for.unwrap().contains(&me));
    assert!(status.recording_seconds_left.unwrap() > 590.0);
    r.client = r.other_client();
    let start = Instant::now();
    while r.status().recording {
        assert!(start.elapsed() < Duration::from_secs(5), "it goes on");
    }
}

#[test]
fn what_a_connection_began_ends_with_it() {
    let mut r = Running::new();
    r.profile("p.toml", &rules(r#"A = "B""#));
    r.keep("p");
    let app = |name: &str| Ask::SetApp {
        names: vec![name.to_owned()],
        because: None,
        reason: None,
    };
    let mut other = r.other_client();
    for ask in [app("editor"), Ask::PlainKeys { on: true }] {
        assert_eq!(other.ask(ask).unwrap().body, Body::Ok(Answer::Done));
    }
    assert_eq!(r.tap("A"), keys(&["A"]), "plain as soon as it is answered");
    assert_eq!(r.fault(app("game")).kind, FaultKind::Busy);
    let Body::Ok(Answer::News { status }) = r.client.ask(Ask::News).unwrap().body else {
        panic!("no news");
    };
    assert_eq!(status.mode, Mode::PlainKeys);
    drop(other);
    let Answer::News { status } = r.hear() else {
        panic!("no news");
    };
    assert_eq!(
        (status.mode, status.running.is_some()),
        (Mode::Remapping, true)
    );
    // That it is held again is the next news, or the same.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(r.tap("A"), keys(&["B"]));
    let mut other = r.other_client();
    assert_eq!(other.ask(app("game")).unwrap().body, Body::Ok(Answer::Done));
}

#[test]
fn a_key_whose_keyboard_is_pulled_out_does_not_wait_any_more() {
    let mut r = Running::new();
    let space = r#"Space = { tap = "Space", hold = "LCtrl", after = 60000 }"#;
    r.profile("p.toml", &rules(space));
    r.keep("p");
    r.record();
    r.press("Space", true);
    std::thread::sleep(Duration::from_millis(50));
    let (all_keys, japanese) = (true, false);
    let last = |r: &mut Running| {
        let Answer::Why { now, .. } = r.ok(Ask::Why { all_keys, japanese }) else {
            panic!("no answer");
        };
        let what = now.facts[0].last().unwrap()["what"].clone();
        (now.cards[0]["kind"].clone(), what)
    };
    assert_ne!(last(&mut r).1, "unplugged");
    r.computer.unplug(r.keyboard);
    std::thread::sleep(Duration::from_millis(50));
    let (undecided, unplugged) = ("undecided".into(), "unplugged".into());
    assert_eq!(last(&mut r), (undecided, unplugged));
}

#[test]
fn only_a_reviewed_stop_can_resume_after_successful_validation() {
    let mut r = Running::new();
    r.desk.give(Order::Session(Presence::Present));
    r.profile("work.toml", &rules(r#"A = "B""#));
    r.keep("work");
    let live = view(&mut r, Ask::Inspect);
    let reload = |recovery| Ask::Reload {
        recovery,
        file: "work.toml".into(),
        expected: Some(live.profile.clone()),
        loaded_ms: Some(live.loaded_ms),
    };
    assert_eq!(r.ok(Ask::Pause), Answer::Done);
    let stopped = r.status().recovery;
    assert!(stopped.is_some());
    assert_eq!(r.fault(reload(None)).kind, FaultKind::Busy);
    r.profile("work.toml", "invalid");
    r.fault(reload(stopped));
    assert_eq!(r.status().mode, Mode::Paused);
    assert_eq!(view(&mut r, Ask::Inspect), live);
    r.profile("work.toml", &rules(r#"A = "C""#));
    assert_eq!(r.ok(reload(stopped)), Answer::Done);
    assert_eq!(r.status().mode, Mode::Remapping);
    assert_ne!(view(&mut r, Ask::Inspect).fingerprint, live.fingerprint);
    assert_eq!(r.fault(reload(stopped)).kind, FaultKind::Busy);
}

#[test]
fn reviewed_save_releases_held_keys_and_never_resumes_a_stop() {
    let mut r = Running::new();
    r.desk.give(Order::Session(Presence::Present));
    r.profile("work.toml", &rules(r#"A = "B""#));
    r.keep("work");
    let old = view(&mut r, Ask::Inspect);
    let edit = |source: &str, live: &Inspection| Ask::ApplyEdit {
        file: "work.toml".into(),
        expected: live.profile.clone(),
        loaded_ms: live.loaded_ms,
        sha256: keyrx_host::load::reviewed_digest(source.as_bytes()),
    };
    let new = rules(r#"A = "C""#);
    r.profile("work.toml", "invalid");
    assert_eq!(r.fault(edit(&new, &old)).kind, FaultKind::Busy);
    assert!(!r.fault(edit("invalid", &old)).problems.is_empty());
    assert_eq!(view(&mut r, Ask::Inspect), old);
    r.profile("work.toml", &new);
    r.press("A", true);
    std::thread::sleep(Duration::from_millis(50));
    let b = keys(&["B"])[0];
    assert_eq!(r.computer.typed_keys(), vec![(b, true)]);
    assert_eq!(r.ok(edit(&new, &old)), Answer::Done);
    r.press("A", false);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(r.computer.typed_keys(), vec![(b, false)]);
    assert!(r.status().stuck_keys.is_empty());
    assert_eq!(r.tap("A"), keys(&["C"]));
    let live = view(&mut r, Ask::Inspect);
    assert_eq!(r.fault(edit(&new, &old)).kind, FaultKind::Busy);
    r.ok(Ask::Pause);
    assert_eq!(r.fault(edit(&new, &live)).kind, FaultKind::Busy);
    assert_eq!(r.status().mode, Mode::Paused);
}
