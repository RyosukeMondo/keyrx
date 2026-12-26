//! Every sentence of the service has a kind and facts, so that a window can say
//! it in its own language.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{profile, Bench};
use keyrx_host::choice::Choice;
use keyrx_host::orders::Order;
use keyrx_host::others::Others;
use keyrx_host::protocol::{AppRulesOff, DeviceState, Fault, FaultKind, Place, Reason};
use serde_json::{json, Value};

const DOCUMENT: &str = include_str!("../../../docs/rebuild/21-linux-host.md");

/// One of each kind; a test counts them.
#[allow(clippy::too_many_lines)]
fn examples() -> Vec<Reason> {
    let text = |t: &str| t.to_owned();
    let place = |line| Place {
        file: "work.toml".into(),
        line,
    };
    let (path, detail) = (text("/dev/input/event3"), text("no such device"));
    let (profile, programs) = (text("work"), vec![text("one"), text("two")]);
    vec![
        Reason::AnotherKeyrx,
        Reason::NoRight { path: path.clone() },
        Reason::HeldByAnother,
        Reason::Gone,
        Reason::CannotRead {
            path,
            detail: detail.clone(),
        },
        Reason::CannotLock {
            detail: detail.clone(),
        },
        Reason::EmergencyKeys,
        Reason::KeysLost,
        Reason::Crashed { times: 3 },
        Reason::CrashesNotCounted {
            detail: detail.clone(),
        },
        Reason::StandsBy {
            programs: programs.clone(),
        },
        Reason::Beside { programs },
        Reason::KeptUnreadable {
            detail: detail.clone(),
        },
        Reason::KeptDamaged,
        Reason::KeptChanged {
            profile: profile.clone(),
        },
        Reason::KeptUnusable {
            profile: profile.clone(),
            because: Box::new(Reason::ProfileReading),
        },
        Reason::RulesOff {
            pattern: text("USB*"),
            rules: 2,
            places: vec![place(3), place(5)],
            because: Box::new(Reason::other("why")),
        },
        Reason::ProgramUnknown {
            rules: 1,
            places: vec![place(9)],
            because: Box::new(Reason::AppsEnded),
        },
        Reason::KeysStayDown {
            keys: vec![text("LCtrl")],
        },
        Reason::AppsNotRunning,
        Reason::AppsEnded,
        Reason::AppsSilent,
        Reason::NotAskedYet,
        Reason::GnomeWayland,
        Reason::KdeDesktopFile,
        Reason::KdeSwitchedOff,
        Reason::DesktopTellsNobody,
        Reason::DesktopSilent,
        Reason::NoWindowManager,
        Reason::WindowManagerSilent,
        Reason::ProgramWithoutName,
        Reason::ServiceEnds,
        Reason::KeysDoNotAnswer,
        Reason::AppsTaken { program: text("p") },
        Reason::AskAgainLater { seconds: 4 },
        Reason::RecordTaken,
        Reason::RecordAsked,
        Reason::NoKeyboard,
        Reason::SessionAway,
        Reason::SessionUnknown,
        Reason::RecordsNothing,
        Reason::NoRules,
        Reason::RulesUnknown,
        Reason::NoTrial,
        Reason::NoSuchProfile {
            profile: profile.clone(),
            folder: text("/profiles"),
        },
        Reason::ProfileHasProblems {
            profile: profile.clone(),
        },
        Reason::ProfileSlow {
            profile,
            limit_ms: 1500,
        },
        Reason::ProfileReading,
        Reason::TooManyPrograms { most: 8 },
        Reason::CannotKeep {
            detail: detail.clone(),
        },
        Reason::Other { detail },
        Reason::Unknown,
    ]
}

/// The table in the document, each kind with its facts.
fn documented() -> Vec<(String, Vec<String>)> {
    let begin = DOCUMENT.find("### Sentences").unwrap();
    let begin = begin + DOCUMENT[begin..].find("| kind | facts |").unwrap();
    let section = &DOCUMENT[begin..];
    let end = section[3..].find("\n##").unwrap();
    let rows = section[..end].lines().filter(|l| l.starts_with("| `"));
    let names = |cell: &str| -> Vec<String> {
        let quoted = cell.split('`').skip(1).step_by(2);
        quoted.map(str::to_owned).collect()
    };
    let row = |line: &str| {
        let cells: Vec<_> = line.split('|').collect();
        (names(cells[1]).remove(0), names(cells[2]))
    };
    rows.map(row).collect()
}

#[test]
fn the_document_lists_every_kind_with_its_facts() {
    let kinds = examples().into_iter().map(|reason| {
        let Value::Object(all) = serde_json::to_value(&reason).unwrap() else {
            panic!("{reason:?}");
        };
        let kind = all["kind"].as_str().unwrap().to_owned();
        let facts = all.keys().filter(|name| *name != "kind").cloned();
        (kind, facts.collect::<Vec<_>>())
    });
    let sorted = |all: Vec<(String, Vec<String>)>| {
        let mut all = all;
        all.iter_mut().for_each(|(_, facts)| facts.sort());
        all.sort();
        all
    };
    assert_eq!(sorted(kinds.collect()), sorted(documented()));
}

#[test]
fn every_kind_has_its_own_text_and_comes_back_from_json() {
    let mut texts = Vec::new();
    for reason in examples() {
        let text = reason.to_string();
        assert!(text.len() > 5 || text == "it is gone", "{reason:?}: {text}");
        assert!(!text.contains("  "), "{text}");
        assert!(!texts.contains(&text), "{text}");
        texts.push(text);
        if reason != Reason::Unknown {
            let line = serde_json::to_string(&reason).unwrap();
            assert_eq!(serde_json::from_str::<Reason>(&line).unwrap(), reason);
        }
    }
    // A kind that is added has to be in `examples`.
    let source = include_str!("../src/protocol/reason.rs");
    let begin = source.find("pub enum Reason {").unwrap();
    let body = &source[begin..begin + source[begin..].find("\n}\n").unwrap()];
    let variant = |line: &&str| {
        let word = line.strip_prefix("    ").unwrap_or_default();
        word.starts_with(|c: char| c.is_ascii_uppercase())
    };
    assert_eq!(body.lines().filter(variant).count(), texts.len());
}

#[test]
fn a_kind_from_a_newer_program_is_no_error() {
    let newer = json!({"kind": "new_thing", "what": 7});
    let read: Reason = serde_json::from_value(newer).unwrap();
    assert_eq!(read, Reason::Unknown);
}

#[test]
fn a_keyboard_that_cannot_be_taken_says_why_in_both_forms() {
    let mut b = Bench::new(Some(profile("ab", "A = \"B\"")));
    b.computer.refuse(Some("the port is on fire"));
    b.plug("kbd");
    let device = b.status().keyboards.remove(0);
    assert_eq!(device.state, DeviceState::Failed);
    assert_eq!(device.reason, Some(Reason::other("the port is on fire")));
    assert_eq!(device.problem.as_deref(), Some("the port is on fire"));

    let mut b = Bench::new(Some(profile("ab", "A = \"B\"")));
    b.computer.another_keyrx(true);
    b.plug("kbd");
    let device = b.status().keyboards.remove(0);
    assert_eq!(device.reason, Some(Reason::AnotherKeyrx));
    assert_eq!(device.problem, Some(Reason::AnotherKeyrx.to_string()));
    // One that works has none.
    let mut b = Bench::new(Some(profile("ab", "A = \"B\"")));
    b.plug("kbd");
    let device = b.status().keyboards.remove(0);
    assert_eq!((device.reason, device.problem), (None, None));
}

#[test]
fn each_note_stands_beside_its_kind() {
    let text = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nA = \"B\"\n\
                [[keyboard.when]]\napp = \"game\"\n[keyboard.when.keys]\nA = \"C\"\n";
    let mut b = Bench::with(Some(common::profile_text("x", text)), |setup| {
        setup.choice = Choice::Named(vec!["kbd".into()]);
        setup.notes = vec![Reason::KeptChanged {
            profile: "x".into(),
        }];
        setup.why_blocked = vec![Reason::Crashed { times: 3 }];
        setup.others = Others {
            running: vec!["another".into()],
            allowed: Vec::new(),
        };
    });
    b.service = b.service.with_in_front(Reason::AppsNotRunning);
    let k = b.plug("kbd");
    let status = b.status();
    let kinds = status.reasons.iter().map(|r| {
        let kind = serde_json::to_value(r).unwrap()["kind"].clone();
        kind.as_str().unwrap().to_owned()
    });
    let kinds: Vec<_> = kinds.collect();
    let all = ["kept_changed", "crashed", "stands_by", "program_unknown"];
    assert_eq!(kinds, all);
    let texts: Vec<_> = status.reasons.iter().map(Reason::to_string).collect();
    assert_eq!(status.notes, texts);
    let AppRulesOff {
        reason, because, ..
    } = status.app_rules_off.unwrap();
    assert_eq!(reason, Reason::AppsNotRunning);
    assert_eq!(because, reason.to_string());
    b.give(Order::Resume);
    b.key(k, "Escape", true);
    b.pass(6_000_000);
    assert!(b.status().reasons.contains(&Reason::EmergencyKeys));
}

#[test]
fn a_fault_has_the_kind_it_always_had_and_the_reason() {
    let kinds = [
        (Reason::SessionAway, FaultKind::NotRecording),
        (Reason::RecordTaken, FaultKind::Busy),
        (Reason::NoTrial, FaultKind::NoTrial),
        (Reason::NoRules, FaultKind::NoProfile),
        (
            Reason::ProfileSlow {
                profile: "p".into(),
                limit_ms: 1500,
            },
            FaultKind::BadProfile,
        ),
    ];
    for (reason, kind) in kinds {
        let fault = Fault::from(reason.clone());
        assert_eq!((fault.kind, fault.message), (kind, reason.to_string()));
        assert_eq!(fault.reason, Some(reason));
    }
}

/// Any program of the user can say why it does not know the program in front.
#[test]
fn what_another_program_says_is_made_harmless() {
    let long = Reason::other("x".repeat(5000)).from_outside();
    assert_eq!(long.to_string().len(), 300);
    let hidden = Reason::NoRight {
        path: "a\u{1b}[2Jb".into(),
    };
    assert!(!hidden.from_outside().to_string().contains('\u{1b}'));
    let plain = Reason::GnomeWayland;
    assert_eq!(plain.clone().from_outside(), plain);
}
