//! The shell and a real service on a pretend computer.

use std::fs;
use std::path::PathBuf;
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
use keyrx_host::orders::Desk;
use keyrx_host::os::KeyboardId;
use keyrx_host::others::Others;
use keyrx_host::profiles::{Kept, Profiles};
use keyrx_host::protocol::Reason;
use keyrx_host::{control, Os, Service, Setup};
use serde_json::Value;
use tempfile::TempDir;

pub const EMPTY: &str = "version = 1\n[[keyboard]]\n[keyboard.keys]\n";

pub const RECORD: Ask = Ask::Record {
    on: true,
    japanese: true,
};

pub struct Setting {
    pub folder: TempDir,
    pub sockets: Vec<PathBuf>,
    pub computer: Computer,
    pub keyboard: KeyboardId,
    pub shell: Shell,
    pub heard: Receiver<Value>,
}

pub fn with(rule: &str) -> String {
    format!("{EMPTY}{rule}\n")
}

/// Why this service does not know the program in front.
pub const NOT_ASKED: Reason = Reason::NotAskedYet;

/// A service with the empty profile "work"; a trial lasts 0.6 s.
pub fn setting() -> Setting {
    let folder = TempDir::new().unwrap();
    let at = |name: &str| folder.path().join(name);
    #[cfg(unix)]
    let socket = at("socket");
    #[cfg(windows)]
    let socket = {
        // Give each parallel test its own pipe, just as it has its own folder.
        let name = folder.path().file_name().unwrap().to_string_lossy();
        PathBuf::from(format!(
            r"\\.\pipe\keyrx-test-{}-{name}",
            std::process::id()
        ))
    };
    let folders = Folders {
        sockets: vec![socket],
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
    let mut service = Service::new(computer.clone(), Unwatched, orders, setup)
        .unwrap()
        .with_in_front(NOT_ASKED);
    #[cfg(windows)]
    let listener = keyrx_os_windows::windows::pipe::Door::open(&folders.sockets[0], false).unwrap();
    #[cfg(all(unix, not(target_os = "macos")))]
    let listener = control::open(&folders.sockets[0]).unwrap();
    #[cfg(target_os = "macos")]
    let listener = {
        use keyrx_host::platform::Platform;
        let mac = keyrx_os_macos::macos::THE_MAC;
        mac.listen(&folders.sockets[0]).unwrap()
    };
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
        sockets: folders.sockets,
        computer,
        keyboard,
        shell,
        heard,
    }
}

impl Setting {
    /// Puts a change of the empty profile on trial.
    pub fn tries(&self, text: &str) -> Result<Value, keyrx_app_core::Refusal> {
        self.shell.try_text("work".into(), text, EMPTY)
    }

    pub fn file(&self) -> String {
        fs::read_to_string(self.folder.path().join("p/work.toml")).unwrap()
    }
    /// The next thing of this kind that comes without a question.
    pub fn hears(&self, is: &str) -> Value {
        loop {
            let heard = self.heard.recv_timeout(Duration::from_secs(5)).unwrap();
            if heard["is"] == is {
                return heard;
            }
        }
    }
    pub fn ended(&self) -> Value {
        self.hears("trial_ended")
    }
    /// The first news in which this is so.
    pub fn news(&self, so: impl Fn(&Value) -> bool) -> Value {
        loop {
            let status = self.hears("news")["status"].take();
            if so(&status) {
                return status;
            }
        }
    }
    pub fn ask(&self, ask: &Ask) -> Value {
        self.shell.ask(ask).unwrap()
    }
    /// Waits until the service holds the keyboard, or no longer.
    pub fn holds(&self, held: bool) {
        let start = Instant::now();
        while self.computer.is_taken(self.keyboard) != held {
            assert!(start.elapsed() < Duration::from_secs(5), "never {held}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    /// Somebody at the keyboard agrees that it is recorded.
    /// The question, and that it began.
    pub fn record(&self) -> (Value, Value) {
        let asked = self.ask(&RECORD);
        self.both(true);
        let began = self.hears("record_began");
        self.both(false);
        (asked, began)
    }
    pub fn both(&self, press: bool) {
        for name in ["Enter", "Space"] {
            let key = Key::from_name(name).unwrap();
            self.computer.key(self.keyboard, key, press);
        }
    }
    /// What the computer gets for one press and release of `key`.
    pub fn press(&self, key: &str) -> String {
        // Asking takes away what was typed so far.
        drop(self.computer.typed_keys());
        let mut all = Vec::new();
        for press in [true, false] {
            self.computer
                .key(self.keyboard, Key::from_name(key).unwrap(), press);
        }
        let start = Instant::now();
        loop {
            all.extend(self.computer.typed_keys());
            if let [.., (key, false)] = all.as_slice() {
                return key.name().unwrap().to_owned();
            }
            assert!(start.elapsed() < Duration::from_secs(5), "nothing came");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
