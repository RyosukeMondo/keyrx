//! A service on a pretend computer whose time stands still.
#![allow(dead_code)]

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use keyrx_engine::{Key, Micros};
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::fake::Computer;
use keyrx_host::load::{Loader, ProfileFiles};
use keyrx_host::orders::{Asker, Desk, NoRecord, Order, Profile, RecordNews, Recorded, TrialNews};
use keyrx_host::os::KeyboardId;
use keyrx_host::others::Others;
use keyrx_host::protocol::{Device, Presence, Status};
use keyrx_host::{Os, Service, Setup};
use keyrx_journal::Recording;

/// No answer takes longer.
pub const LIMIT: Duration = Duration::from_secs(10);

pub const TRIAL: Micros = 15_000_000;

pub fn key(name: &str) -> Key {
    Key::from_name(name).unwrap()
}

/// A profile for all keyboards with these rules.
pub fn profile(name: &str, rules: &str) -> Profile {
    profile_text(
        name,
        &format!("version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n{rules}"),
    )
}

pub fn profile_text(name: &str, text: &str) -> Profile {
    Profile {
        name: name.into(),
        loaded: ProfileFiles::in_this_process().read_plain(text).unwrap(),
    }
}

pub fn setup(profile: Option<Profile>) -> Setup {
    Setup {
        choice: Choice::Named(vec!["kbd".into(), "two".into()]),
        profile,
        trial: TRIAL,
        crashes: 0,
        block: None,
        notes: Vec::new(),
        why_blocked: Vec::new(),
        record_without_session: false,
        others: Others::default(),
    }
}

pub struct Bench {
    pub computer: Computer,
    pub service: Service<Computer, Unwatched>,
    pub desk: Desk,
}

impl Bench {
    pub fn new(profile: Option<Profile>) -> Self {
        Self::with(profile, |_| {})
    }

    pub fn with(profile: Option<Profile>, change: impl FnOnce(&mut Setup)) -> Self {
        let computer = Computer::stepped();
        let (desk, orders) = Desk::new(computer.waker());
        let mut setup = setup(profile);
        change(&mut setup);
        let service = Service::new(computer.clone(), Unwatched, orders, setup).unwrap();
        desk.give(Order::Session(Presence::Present));
        Self {
            computer,
            service,
            desk,
        }
    }

    /// Two rounds: one to hear of a change, one to act on it.
    pub fn turn(&mut self) {
        for _ in 0..2 {
            assert_eq!(self.service.turn().unwrap(), None);
        }
    }

    pub fn plug(&mut self, name: &str) -> KeyboardId {
        let id = self.computer.plug(&[name]);
        self.turn();
        id
    }

    pub fn key(&mut self, id: KeyboardId, name: &str, press: bool) {
        self.computer.key(id, key(name), press);
        self.turn();
    }

    /// Time passes and the service wakes up whenever it asked to.
    pub fn pass(&mut self, time: Micros) {
        let end = self.computer.now() + time;
        // With a deadline that never goes away it would turn for ever.
        for turns in 0.. {
            if self.service.next_wake() >= end {
                break;
            }
            assert!(turns < 100_000, "it wakes up again and again");
            let due = self.service.next_wake();
            self.computer.pass(due.saturating_sub(self.computer.now()));
            self.turn();
        }
        self.computer.pass(end - self.computer.now());
        self.turn();
    }

    pub fn give(&mut self, order: Order) {
        assert!(self.desk.give(order));
        self.turn();
    }

    pub fn try_out(&mut self, profile: Profile, owner: u64) -> Receiver<TrialNews> {
        let (tell, news) = channel();
        let tell = Box::new(move |n| {
            let _ = tell.send(n);
        });
        self.give(Order::Use {
            profile,
            owner,
            tell,
        });
        news
    }

    /// What was recorded for `owner` under the rules that are in use.
    pub fn take(&mut self, owner: u64) -> Option<Recording> {
        self.recorded(owner).map(|r| r.now.recording)
    }

    /// All that was recorded for `owner`.
    pub fn recorded(&mut self, owner: u64) -> Option<Recorded> {
        let (reply, taken) = channel();
        self.give(Order::Take(owner, reply));
        taken.recv_timeout(LIMIT).unwrap()
    }

    /// Asks to record. What the loop says about it, or why it refuses at once.
    pub fn ask_to_record(&mut self, owner: u64) -> Result<Receiver<RecordNews>, NoRecord> {
        let ((said, news), (reply, answer)) = (channel(), channel());
        let tell = Box::new(move |n| {
            let _ = said.send(n);
        });
        let asker = Asker {
            owner,
            program: format!("program {owner}"),
            japanese: false,
        };
        self.give(Order::Record { asker, tell, reply });
        answer.recv_timeout(LIMIT).unwrap().map(|()| news)
    }

    /// Asks to record as owner 1 and confirms it on `id`.
    pub fn record(&mut self, id: KeyboardId) {
        self.ask_to_record(1).unwrap();
        self.confirm(id);
    }

    pub fn confirm(&mut self, id: KeyboardId) {
        self.key(id, "Enter", true);
        self.key(id, "Space", true);
        self.pass(1_000_000);
        self.key(id, "Space", false);
        self.key(id, "Enter", false);
        assert!(self.status().recording);
    }

    pub fn status(&mut self) -> Status {
        let (reply, answer) = channel();
        self.give(Order::Status(reply));
        answer.recv_timeout(LIMIT).unwrap()
    }

    pub fn devices(&mut self) -> Vec<Device> {
        let (reply, answer) = channel();
        self.give(Order::Devices(reply));
        answer.recv_timeout(LIMIT).unwrap()
    }

    /// What the desktop got since the last call, like `+A -A`.
    pub fn typed(&self) -> String {
        let keys = self.computer.typed_keys().into_iter();
        let keys = keys.map(|(key, press)| {
            let sign = if press { '+' } else { '-' };
            format!("{sign}{}", key.name().unwrap())
        });
        keys.collect::<Vec<_>>().join(" ")
    }
}
