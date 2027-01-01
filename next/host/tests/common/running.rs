//! A service with a socket, on a pretend computer where time passes.
#![allow(dead_code)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use keyrx_engine::Key;
use keyrx_host::answers::Answers;
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::client::Client;
use keyrx_host::control;
use keyrx_host::fake::{Computer, Limit};
use keyrx_host::load::{Loaded, Loader, Problem, ProfileFiles};
use keyrx_host::orders::Desk;
use keyrx_host::os::KeyboardId;
use keyrx_host::others::Others;
use keyrx_host::profiles::{Kept, Profiles};
use keyrx_host::protocol::{Answer, Ask, Body, Fault, Inspection, Status};
use keyrx_host::{Os, Service, Setup};
use tempfile::TempDir;

pub struct Running {
    pub folder: TempDir,
    pub computer: Computer,
    pub desk: Desk,
    pub keyboard: KeyboardId,
    pub client: Client,
    _limit: Limit,
}

pub fn rules(rules: &str) -> String {
    format!("version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n{rules}\n")
}

pub fn view(r: &mut Running, ask: Ask) -> Inspection {
    let Answer::Inspection { live: Some(view) } = r.ok(ask) else {
        panic!("no profile");
    };
    *view
}

/// `ProfileFiles`, and a form that takes for ever.
struct Slow;

impl Loader for Slow {
    fn endings(&self) -> &[&str] {
        &["toml", "rhai", "slow"]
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
    pub fn new() -> Self {
        Self::in_folder(tempfile::tempdir().unwrap())
    }

    pub fn in_folder(folder: TempDir) -> Self {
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
            others: Others::default(),
        };
        let mut service = Service::new(computer.clone(), Unwatched, orders, setup).unwrap();
        let _ = std::fs::remove_file(place.join("socket"));
        let listener = control::open(&place.join("socket")).unwrap();
        let kept = Mutex::new(kept);
        let answers = Answers {
            desk: desk.clone(),
            profiles,
            kept,
        };
        control::serve(listener, Arc::new(answers)).unwrap();
        std::thread::spawn(move || service.run().unwrap());
        let client = Client::connect(&place.join("socket")).unwrap();
        Self {
            folder,
            computer,
            desk,
            keyboard,
            client,
            _limit: Limit::new(),
        }
    }

    pub fn profile(&self, file: &str, text: &str) {
        std::fs::write(self.folder.path().join("profiles").join(file), text).unwrap();
    }

    pub fn other_client(&self) -> Client {
        Client::connect(&self.folder.path().join("socket")).unwrap()
    }

    pub fn ok(&mut self, ask: Ask) -> Answer {
        match self.client.ask(ask).unwrap().body {
            Body::Ok(answer) => answer,
            Body::Error(fault) => panic!("{fault:?}"),
        }
    }

    pub fn fault(&mut self, ask: Ask) -> Fault {
        match self.client.ask(ask).unwrap().body {
            Body::Ok(answer) => panic!("{answer:?}"),
            Body::Error(fault) => fault,
        }
    }

    pub fn status(&mut self) -> Status {
        match self.ok(Ask::Status) {
            Answer::Status(status) => status,
            other => panic!("{other:?}"),
        }
    }

    pub fn try_out(&mut self, profile: &str) -> Answer {
        let profile = profile.to_owned();
        self.ok(Ask::Use { profile })
    }

    pub fn keep(&mut self, profile: &str) {
        self.try_out(profile);
        self.client.say(Ask::Keep).unwrap();
        // The end of the trial comes first, or the answer to `keep`.
        let limit = Some(Duration::from_secs(2));
        let two = [(); 2].map(|()| self.client.hear(limit).unwrap().body);
        assert!(two.contains(&Body::Ok(Answer::Done)), "{two:?}");
    }

    pub fn hear(&mut self) -> Answer {
        let limit = Some(Duration::from_secs(3));
        match self.client.hear(limit).unwrap().body {
            Body::Ok(answer) => answer,
            Body::Error(fault) => panic!("{fault:?}"),
        }
    }

    pub fn press(&self, name: &str, press: bool) {
        let key = Key::from_name(name).unwrap();
        self.computer.key(self.keyboard, key, press);
    }

    pub fn record(&mut self) {
        let asked = self.ok(Ask::Record {
            on: true,
            japanese: false,
        });
        assert!(matches!(asked, Answer::ConfirmOnKeyboard { .. }));
        ["Enter", "Space"].iter().for_each(|k| self.press(k, true));
        assert_eq!(self.hear(), Answer::RecordBegan { seconds: 600.0 });
        ["Enter", "Space"].iter().for_each(|k| self.press(k, false));
    }

    pub fn tap(&self, name: &str) -> Vec<Key> {
        let key = Key::from_name(name).unwrap();
        let _ = self.computer.typed_keys();
        self.computer.key(self.keyboard, key, true);
        self.computer.key(self.keyboard, key, false);
        std::thread::sleep(Duration::from_millis(30));
        let typed = self.computer.typed_keys().into_iter();
        typed.filter(|t| t.1).map(|t| t.0).collect()
    }
}

pub fn keys(names: &[&str]) -> Vec<Key> {
    let key = |n: &&str| Key::from_name(n).unwrap();
    names.iter().map(key).collect()
}
