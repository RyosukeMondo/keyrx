//! The socket and the profiles, with a loop that runs on a pretend computer.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use keyrx_engine::Key;
use keyrx_host::answers::Answers;
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::client::Client;
use keyrx_host::control;
use keyrx_host::fake::Computer;
use keyrx_host::load::{Loaded, Loader, Problem, ProfileFiles};
use keyrx_host::orders::Desk;
use keyrx_host::os::KeyboardId;
use keyrx_host::profiles::{Kept, Profiles};
use keyrx_host::protocol::{Answer, Ask, Body, Ended, Fault, FaultKind, Mode, Status};
use keyrx_host::{Os, Service, Setup};
use tempfile::TempDir;

struct Running {
    folder: TempDir,
    computer: Computer,
    keyboard: KeyboardId,
    client: Client,
}

fn rules(rules: &str) -> String {
    format!("version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n{rules}\n")
}

/// `ProfileFiles`, and a form that takes for ever.
struct Slow;

impl Loader for Slow {
    fn endings(&self) -> &[&str] {
        &["toml", "slow"]
    }
    fn load(&self, file: &Path, limit: Duration) -> Result<Loaded, Vec<Problem>> {
        if file.extension().unwrap() == "slow" {
            std::thread::sleep(Duration::from_millis(600));
        }
        ProfileFiles::in_this_process().load(file, limit)
    }
    fn plain(&self, keymap: &keyrx_engine::Keymap) -> Result<String, Problem> {
        ProfileFiles::in_this_process().plain(keymap)
    }
    fn read_plain(&self, text: &str) -> Result<Loaded, Vec<Problem>> {
        ProfileFiles::in_this_process().read_plain(text)
    }
}

impl Running {
    fn new() -> Self {
        Self::in_folder(tempfile::tempdir().unwrap())
    }

    fn in_folder(folder: TempDir) -> Self {
        let place = folder.path();
        std::fs::create_dir_all(place.join("profiles")).unwrap();
        let limit = Duration::from_millis(200);
        let profiles = Profiles::new(place.join("profiles"), Arc::new(Slow), limit);
        let kept = Kept::new(place, Arc::new(Slow));
        let (profile, notes) = kept.read(&profiles);
        let computer = Computer::live();
        let keyboard = computer.plug(&["kbd"]);
        let (desk, orders) = Desk::new(computer.waker());
        let setup = Setup {
            choice: Choice::Named(vec!["kbd".into()]),
            profile,
            trial: 300_000,
            crashes: 0,
            block: None,
            notes,
            why_blocked: Vec::new(),
            record_without_session: true,
        };
        let mut service = Service::new(computer.clone(), Unwatched, orders, setup).unwrap();
        let _ = std::fs::remove_file(place.join("socket"));
        let listener = control::open(&place.join("socket")).unwrap();
        let kept = Mutex::new(kept);
        let answers = Answers {
            desk,
            profiles,
            kept,
        };
        control::serve(listener, Arc::new(answers)).unwrap();
        std::thread::spawn(move || service.run().unwrap());
        let client = Client::connect(&place.join("socket")).unwrap();
        Self {
            folder,
            computer,
            keyboard,
            client,
        }
    }

    fn profile(&self, file: &str, text: &str) {
        std::fs::write(self.folder.path().join("profiles").join(file), text).unwrap();
    }

    fn other_client(&self) -> Client {
        Client::connect(&self.folder.path().join("socket")).unwrap()
    }

    fn ok(&mut self, ask: Ask) -> Answer {
        match self.client.ask(ask).unwrap().body {
            Body::Ok(answer) => answer,
            Body::Error(fault) => panic!("{fault:?}"),
        }
    }

    fn fault(&mut self, ask: Ask) -> Fault {
        match self.client.ask(ask).unwrap().body {
            Body::Ok(answer) => panic!("{answer:?}"),
            Body::Error(fault) => fault,
        }
    }

    fn status(&mut self) -> Status {
        match self.ok(Ask::Status) {
            Answer::Status(status) => status,
            other => panic!("{other:?}"),
        }
    }

    fn try_out(&mut self, profile: &str) -> Answer {
        let profile = profile.to_owned();
        self.ok(Ask::Use { profile })
    }

    fn keep(&mut self, profile: &str) {
        self.try_out(profile);
        self.client.say(Ask::Keep).unwrap();
        // The end of the trial comes first, or the answer to `keep`.
        let limit = Some(Duration::from_secs(2));
        let two = [(); 2].map(|()| self.client.hear(limit).unwrap().body);
        assert!(two.contains(&Body::Ok(Answer::Done)), "{two:?}");
    }

    fn hear(&mut self) -> Answer {
        let limit = Some(Duration::from_secs(3));
        match self.client.hear(limit).unwrap().body {
            Body::Ok(answer) => answer,
            Body::Error(fault) => panic!("{fault:?}"),
        }
    }

    fn press(&self, name: &str, press: bool) {
        let key = Key::from_name(name).unwrap();
        self.computer.key(self.keyboard, key, press);
    }

    fn record(&mut self) {
        let asked = self.ok(Ask::Record { on: true });
        assert!(matches!(asked, Answer::ConfirmOnKeyboard { .. }));
        ["Enter", "Space"].iter().for_each(|k| self.press(k, true));
        assert_eq!(self.hear(), Answer::RecordBegan);
        ["Enter", "Space"].iter().for_each(|k| self.press(k, false));
    }

    fn tap(&self, name: &str) -> Vec<Key> {
        let key = Key::from_name(name).unwrap();
        let _ = self.computer.typed_keys();
        self.computer.key(self.keyboard, key, true);
        self.computer.key(self.keyboard, key, false);
        std::thread::sleep(Duration::from_millis(30));
        let typed = self.computer.typed_keys().into_iter();
        typed.filter(|t| t.1).map(|t| t.0).collect()
    }
}

fn keys(names: &[&str]) -> Vec<Key> {
    let key = |n: &&str| Key::from_name(n).unwrap();
    names.iter().map(key).collect()
}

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
