//! The shell against the service itself, which runs on a pretend computer: no
//! keyboard of this machine is opened.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use keyrx_app_core::{Ask, Folders, Shell};
use keyrx_engine::Key;
use keyrx_host::answers::Answers;
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::fake::Computer;
use keyrx_host::load::ProfileFiles;
use keyrx_host::others::Others;
use keyrx_host::orders::Desk;
use keyrx_host::os::KeyboardId;
use keyrx_host::profiles::{Kept, Profiles};
use keyrx_host::{control, Os, Service, Setup};
use serde_json::Value;
use tempfile::TempDir;

const EMPTY: &str = "version = 1\n[[keyboard]]\n[keyboard.keys]\n";

struct Setting {
    folder: TempDir,
    computer: Computer,
    keyboard: KeyboardId,
    shell: Shell,
    ended: Receiver<Value>,
}

fn with(rule: &str) -> String {
    format!("{EMPTY}{rule}\n")
}

/// A service with the empty profile "work"; a trial lasts 0.6 s.
fn setting() -> Setting {
    let folder = TempDir::new().unwrap();
    let at = |name: &str| folder.path().join(name);
    let folders = Folders {
        socket: at("socket"),
        profiles: at("p"),
        state: at("s"),
    };
    fs::create_dir(&folders.profiles).unwrap();
    fs::write(at("p/work.toml"), EMPTY).unwrap();
    let loader = || Arc::new(ProfileFiles::in_this_process());
    let computer = Computer::live();
    let keyboard = computer.plug(&["kbd"]);
    let (desk, orders) = Desk::new(computer.waker());
    let setup = Setup {
        choice: Choice::Named(vec!["kbd".into()]),
        profile: None,
        trial: 600_000,
        crashes: 0,
        block: None,
        notes: Vec::new(),
        why_blocked: Vec::new(),
        record_without_session: true,
        others: Others::default(),
    };
    let mut service = Service::new(computer.clone(), Unwatched, orders, setup).unwrap();
    let listener = control::open(&folders.socket).unwrap();
    let profiles = Profiles::new(folders.profiles.clone(), loader(), Duration::from_secs(5));
    let kept = Mutex::new(Kept::new(&at("host"), loader()));
    control::serve(
        listener,
        Arc::new(Answers {
            desk,
            profiles,
            kept,
        }),
    )
    .unwrap();
    std::thread::spawn(move || service.run().unwrap());
    let (tell, ended) = channel();
    let shell = Shell::new(&folders, move |end| tell.send(end).unwrap());
    Setting {
        folder,
        computer,
        keyboard,
        shell,
        ended,
    }
}

impl Setting {
    fn file(&self) -> String {
        fs::read_to_string(self.folder.path().join("p/work.toml")).unwrap()
    }
    fn ended(&self) -> Value {
        self.ended.recv_timeout(Duration::from_secs(5)).unwrap()
    }
    fn ask(&self, ask: &Ask) -> Value {
        self.shell.ask(ask).unwrap()
    }
    /// Waits until the service holds the keyboard, or no longer.
    fn holds(&self, held: bool) {
        let start = Instant::now();
        while self.computer.is_taken(self.keyboard) != held {
            assert!(start.elapsed() < Duration::from_secs(5), "never {held}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn record(&self) {
        self.ask(&Ask::Record { on: true });
        // The service asks somebody at the keyboard whether it may.
        for press in [true, false] {
            for name in ["Enter", "Space"] {
                let key = Key::from_name(name).unwrap();
                self.computer.key(self.keyboard, key, press);
            }
            std::thread::sleep(Duration::from_millis(1_200));
            assert_eq!(self.ask(&Ask::Status)["recording"], true);
        }
    }
    /// What the computer gets for one press and release of `key`.
    fn press(&self, key: &str) -> String {
        let before = self.computer.typed_keys().len();
        for press in [true, false] {
            self.computer
                .key(self.keyboard, Key::from_name(key).unwrap(), press);
        }
        let start = Instant::now();
        loop {
            let all = self.computer.typed_keys();
            if let [.., (key, false)] = all.get(before..).unwrap_or_default() {
                return key.name().unwrap().to_owned();
            }
            assert!(start.elapsed() < Duration::from_secs(5), "nothing came");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn a_change_works_at_once_and_stays_when_it_is_kept() {
    let s = setting();
    let text = with("CapsLock = \"Escape\"");
    let trial = s.shell.try_text("work".into(), &text).unwrap();
    assert_eq!(trial["is"], "trial");
    s.holds(true);
    assert_eq!(s.press("CapsLock"), "Escape");
    let status = s.ask(&Ask::Status);
    assert!(
        status["trial_seconds_left"].is_number() && status["recording"] == false,
        "{status}"
    );
    s.ask(&Ask::Keep);
    assert_eq!(s.ended()["kept"], true);
    s.shell.leave();
    assert_eq!(s.file(), text);
}

#[test]
fn a_change_nobody_keeps_is_gone_from_the_file_too() {
    let s = setting();
    s.shell
        .try_text("work".into(), &with("CapsLock = \"Escape\""))
        .unwrap();
    let end = s.ended();
    assert_eq!(
        (&end["kept"], &end["because"]),
        (&false.into(), &"time".into())
    );
    assert_eq!(s.file(), EMPTY);
}

#[test]
fn a_second_change_during_a_trial_takes_its_place() {
    let s = setting();
    s.shell.try_text("work".into(), &with("A = \"B\"")).unwrap();
    s.shell.try_text("work".into(), &with("A = \"C\"")).unwrap();
    assert_eq!(s.ended()["because"], "replaced");
    assert_eq!(s.file(), with("A = \"C\""));
    assert_eq!(s.ended()["kept"], false);
    assert_eq!(s.file(), EMPTY);
}

#[test]
fn a_refusal_says_where_and_changes_nothing() {
    let s = setting();
    let refusal = s
        .shell
        .try_text("work".into(), &with("CapsLock = \"Escpae\""))
        .unwrap_err();
    let place = &refusal.problems.first().unwrap()["place"];
    assert_eq!(place["line"], 4, "{refusal:?}");
    assert_eq!(s.file(), EMPTY);
}

#[test]
fn a_listening_field_gets_plain_keys_until_the_window_closes() {
    let s = setting();
    s.shell.try_text("work".into(), &with("A = \"B\"")).unwrap();
    s.ask(&Ask::Keep);
    s.holds(true);
    s.shell.plain_keys(true).unwrap();
    s.holds(false);
    s.shell.leave();
    s.holds(true);
    assert_eq!(s.press("A"), "B");
}

#[test]
fn a_window_that_dies_or_falls_silent_leaves_no_pause_behind() {
    let mut s = setting();
    s.shell.try_text("work".into(), &with("A = \"B\"")).unwrap();
    s.ask(&Ask::Keep);
    s.holds(true);
    // The page is stuck, the program is not.
    s.shell = s.shell.with_patience(Duration::from_millis(300));
    s.shell.plain_keys(true).unwrap();
    s.holds(false);
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(100));
        s.shell.plain_keys(true).unwrap();
    }
    assert!(!s.computer.is_taken(s.keyboard), "renewed all the while");
    s.holds(true);
    // The program ends without a word: only its connection closes.
    s.shell = s.shell.with_patience(Duration::from_secs(600));
    s.shell.plain_keys(true).unwrap();
    s.holds(false);
    drop(s.shell);
    let start = Instant::now();
    while !s.computer.is_taken(s.keyboard) {
        assert!(start.elapsed() < Duration::from_secs(5), "still paused");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_recording_ends_with_the_window_that_shows_it() {
    let s = setting();
    s.shell.try_text("work".into(), &with("A = \"B\"")).unwrap();
    s.ask(&Ask::Keep);
    s.holds(true);
    s.record();
    s.press("A");
    s.shell.leave();
    assert_eq!(s.ask(&Ask::Status)["recording"], false);
}

#[test]
fn a_recording_explains_and_asks_before_it_is_saved() {
    let s = setting();
    let text = with("F = { tap = \"F\", hold = \"LCtrl\" }");
    s.shell.try_text("work".into(), &text).unwrap();
    s.ask(&Ask::Keep);
    s.holds(true);
    s.record();
    s.press("F");
    let why = s.ask(&Ask::Why {
        all_keys: true,
        japanese: true,
    });
    assert_eq!(
        (&why["cards"][0]["key"], &why["places"][0]["line"]),
        (&"F".into(), &4.into())
    );
    let save = |confirmed| {
        s.ask(&Ask::Save {
            all_keys: false,
            confirmed,
        })
    };
    assert_eq!(save(false)["is"], "confirm");
    assert_eq!(save(true)["is"], "saved");
}
