//! A service on a pretend computer whose time stands still.
#![allow(dead_code)]

use std::sync::mpsc::{channel, Receiver};

use keyrx_engine::{Key, Micros};
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::fake::Computer;
use keyrx_host::load::{Loader, ProfileFiles};
use keyrx_host::orders::{Desk, Order, Profile, TrialNews};
use keyrx_host::os::KeyboardId;
use keyrx_host::protocol::{Device, Status};
use keyrx_host::{Os, Service, Setup};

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
        let mut setup = Setup {
            choice: Choice::Named(vec!["kbd".into(), "two".into()]),
            profile,
            trial: TRIAL,
            crashes: 0,
            pass_through: false,
            notes: Vec::new(),
        };
        change(&mut setup);
        let service = Service::new(computer.clone(), Unwatched, orders, setup).unwrap();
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
        while self.service.next_wake() < end {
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

    pub fn status(&mut self) -> Status {
        let (reply, answer) = channel();
        self.give(Order::Status(reply));
        answer.recv().unwrap()
    }

    pub fn devices(&mut self) -> Vec<Device> {
        let (reply, answer) = channel();
        self.give(Order::Devices(reply));
        answer.recv().unwrap()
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
