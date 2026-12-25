//! The shell against the service itself, which runs on a pretend computer: no
//! keyboard of this machine is opened.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use keyrx_app_core::{Ask, Folders, Link, Shell};
use keyrx_engine::Key;
use keyrx_host::answers::Answers;
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::fake::Computer;
use keyrx_host::load::ProfileFiles;
use keyrx_host::orders::Desk;
use keyrx_host::os::KeyboardId;
use keyrx_host::others::Others;
use keyrx_host::profiles::{Kept, Profiles};
use keyrx_host::{control, Os, Service, Setup};
use serde_json::Value;
use tempfile::TempDir;

const EMPTY: &str = "version = 1\n[[keyboard]]\n[keyboard.keys]\n";

const RECORD: Ask = Ask::Record {
    on: true,
    japanese: true,
};

struct Setting {
    folder: TempDir,
    computer: Computer,
    keyboard: KeyboardId,
    shell: Shell,
    heard: Receiver<Value>,
}

fn with(rule: &str) -> String {
    format!("{EMPTY}{rule}\n")
}

/// A service with the empty profile "work"; a trial lasts 0.6 s.
fn setting() -> Setting {
    let folder = TempDir::new().unwrap();
    let at = |name: &str| folder.path().join(name);
    let folders = Folders {
        sockets: vec![at("socket")],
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
    let listener = control::open(&folders.sockets[0]).unwrap();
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
    let (tell, heard) = channel();
    let shell = Shell::new(&folders, move |heard| drop(tell.send(heard)));
    Setting {
        folder,
        computer,
        keyboard,
        shell,
        heard,
    }
}

impl Setting {
    fn file(&self) -> String {
        fs::read_to_string(self.folder.path().join("p/work.toml")).unwrap()
    }
    /// The next thing of this kind that comes without a question.
    fn hears(&self, is: &str) -> Value {
        loop {
            let heard = self.heard.recv_timeout(Duration::from_secs(5)).unwrap();
            if heard["is"] == is {
                return heard;
            }
        }
    }
    fn ended(&self) -> Value {
        self.hears("trial_ended")
    }
    /// The first news in which this is so.
    fn news(&self, so: impl Fn(&Value) -> bool) -> Value {
        loop {
            let status = self.hears("news")["status"].take();
            if so(&status) {
                return status;
            }
        }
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
    /// Somebody at the keyboard agrees that it is recorded.
    /// The question, and that it began.
    fn record(&self) -> (Value, Value) {
        let asked = self.ask(&RECORD);
        self.both(true);
        let began = self.hears("record_began");
        self.both(false);
        (asked, began)
    }
    fn both(&self, press: bool) {
        for name in ["Enter", "Space"] {
            let key = Key::from_name(name).unwrap();
            self.computer.key(self.keyboard, key, press);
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

/// The service talks to eight programs. The window learns that from its first
/// question, and is let in as soon as one of them goes.
#[test]
fn a_window_too_many_is_told_so_and_gets_the_next_place() {
    let s = setting();
    let socket = vec![s.folder.path().join("socket")];
    let mut others: Vec<Link> = Vec::new();
    for _ in 0..8 {
        let link = Link::new(socket.clone(), Arc::new(|_, _| {}));
        link.ask(&Ask::Status).unwrap();
        others.push(link);
    }
    assert_eq!(s.shell.ask(&Ask::News).unwrap_err().kind, "busy");
    assert_eq!(s.shell.ask(&Ask::News).unwrap_err().kind, "busy");
    others.pop();
    let start = Instant::now();
    while let Err(e) = s.shell.ask(&Ask::News) {
        assert_eq!(e.kind, "busy");
        assert!(start.elapsed() < Duration::from_secs(5), "never let in");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Asked again and confirmed, a recording has all its time anew and all it had.
#[test]
fn a_recording_goes_on_with_what_it_has() {
    let s = setting();
    s.shell.try_text("work".into(), &with("A = \"B\"")).unwrap();
    s.holds(true);
    s.ask(&Ask::Keep);
    s.record();
    assert_eq!(s.press("A"), "B");
    let (asked, began) = s.record();
    assert_eq!(asked["is"], "confirm_on_keyboard");
    assert_eq!(began["seconds"], 600.0);
    let why = Ask::Why {
        all_keys: true,
        japanese: false,
    };
    assert_eq!(s.ask(&why)["cards"][0]["key"], "A");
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

/// The window says so on the button: applying ends a pause, and the pause is
/// back if nobody keeps the rules.
#[test]
fn a_pause_ends_for_a_trial_and_comes_back_with_the_old_rules() {
    let s = setting();
    s.ask(&Ask::Pause);
    let text = with("CapsLock = \"Escape\"");
    s.shell.try_text("work".into(), &text).unwrap();
    s.holds(true);
    assert_eq!(s.press("CapsLock"), "Escape");
    s.ask(&Ask::Back);
    assert_eq!(s.ended()["because"], "asked");
    s.holds(false);
    assert_eq!(s.ask(&Ask::Status)["mode"], "paused");
    // Kept, it is over.
    s.shell.try_text("work".into(), &text).unwrap();
    s.ask(&Ask::Keep);
    s.holds(true);
    assert_eq!(s.ask(&Ask::Status)["mode"], "remapping");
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
    let start = Instant::now();
    while s.ask(&Ask::Status)["recording"] == true {
        assert!(start.elapsed() < Duration::from_secs(5), "it goes on");
        std::thread::sleep(Duration::from_millis(5));
    }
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

/// Every answer that the page reads, as the real service gives it. The tests of
/// the page (`next/app/tests/unit/service-answers.test.ts`) read the same file,
/// so neither can change alone. `UPDATE=1` writes it anew.
#[test]
fn the_page_and_the_service_mean_the_same_messages() {
    let s = setting();
    let mut told = serde_json::Map::new();
    let mut keep = |name: &str, value: Value| drop(told.insert(name.into(), value));
    keep("news", s.ask(&Ask::News));
    let text = with("F = { tap = \"F\", hold = \"LCtrl\" }\nCapsLock = \"Escape\"");
    keep("trial", s.shell.try_text("work".into(), &text).unwrap());
    keep("news_on_trial", s.news(|n| n["keyboards_held"] == 1));
    keep("rules", s.ask(&Ask::Rules));
    s.ask(&Ask::Keep);
    keep("trial_ended", s.ended());
    let kept = s.news(|n| n["trial_seconds_left"].is_null());
    s.shell.plain_keys(true).unwrap();
    let plain = s.news(|n| n["mode"] == "plain_keys");
    assert!(plain["running"].is_null(), "{plain}");
    keep("news_plain_keys", plain);
    s.shell.plain_keys(false).unwrap();
    let again = s.news(|n| n["mode"] == "remapping");
    assert_eq!(again["running"], kept["running"]);
    s.holds(true);
    let (asked, began) = s.record();
    keep("confirm", asked);
    keep("record_began", began);
    let mut recording = s.news(|n| n["recording"] == true);
    // This test program, which has another place and number each time.
    let program = recording["recording_for"].take();
    assert!(program.as_str().unwrap().contains("real_service"));
    recording["recording_for"] = "/usr/bin/keyrx-app (1)".into();
    keep("news_recording", recording);
    s.press("CapsLock");
    let ask = Ask::Why {
        all_keys: true,
        japanese: false,
    };
    let why = s.ask(&ask);
    assert_eq!(why["facts"][0][1]["rule"], why["rules"][0], "{why}");
    assert_eq!(why["fingerprint"], again["running"]["fingerprint"]);
    keep("why", why);
    s.ask(&Ask::Pause);
    keep("record_ended", s.hears("record_ended"));
    s.shell.ask(&Ask::News).unwrap();
    let paused = s.ask(&Ask::Status);
    assert_eq!(paused["recording"], false);
    keep("not_recording", refusal(&s, &RECORD));
    s.ask(&Ask::Resume);
    s.holds(true);
    s.ask(&RECORD);
    s.ask(&Ask::Record {
        on: false,
        japanese: false,
    });
    keep("record_refused", s.hears("record_refused"));
    same_as_the_file(&Value::Object(told));
}

fn refusal(s: &Setting, ask: &Ask) -> Value {
    serde_json::to_value(s.shell.ask(ask).unwrap_err()).unwrap()
}

/// Times differ from run to run; everything else does not.
fn without_times(value: &Value) -> Value {
    match value {
        Value::Number(_) => 0.into(),
        Value::Array(all) => all.iter().map(without_times).collect(),
        Value::Object(all) => {
            let fields = all.iter().map(|(k, v)| (k.clone(), without_times(v)));
            Value::Object(fields.collect())
        }
        other => other.clone(),
    }
}

fn same_as_the_file(told: &Value) {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/unit/service-answers.json"
    );
    if std::env::var_os("UPDATE").is_some() {
        fs::write(file, format!("{told:#}\n")).unwrap();
    }
    let kept: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(without_times(told), without_times(&kept));
}
