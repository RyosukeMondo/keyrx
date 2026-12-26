//! The whole service on a pretend Mac.
#![allow(dead_code)]

use std::sync::Arc;

use keyrx_engine::Key;
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::load::{Loaded, Loader, ProfileFiles};
use keyrx_host::orders::{Desk, Order, Profile};
use keyrx_host::others::Others;
use keyrx_host::protocol::Status;
use keyrx_host::{Os, Service, Setup};
use keyrx_os_macos::board::Board;
use keyrx_os_macos::fake::Mac;
use keyrx_os_macos::keys::Place;
use keyrx_os_macos::os::MacOs;

pub const RULES: &str = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n";
pub const SPACE: &str = r#"Space = { tap = "Space", hold = "LCtrl", after = 200 }"#;

/// The keyboard of Apple and the Japanese PC keyboard of every test.
pub const APPLE: u64 = 0x1_0000_0001;
pub const PC: u64 = 0x1_0000_0002;

pub struct Bench {
    pub mac: Mac,
    pub board: &'static Board,
    pub desk: Desk,
    pub service: Service<MacOs<Mac>, Unwatched>,
}

pub fn place(name: &str) -> Place {
    Place::of_key(Key::from_name(name).unwrap()).unwrap()
}

pub fn read(text: &str) -> Loaded {
    ProfileFiles::in_this_process().read_plain(text).unwrap()
}

pub fn setup(loaded: Loaded) -> Setup {
    Setup {
        choice: Choice::All,
        profile: Some(Profile {
            name: "test".into(),
            loaded,
        }),
        trial: 15_000_000,
        crashes: 0,
        block: None,
        notes: Vec::new(),
        why_blocked: Vec::new(),
        record_without_session: false,
        others: Others::default(),
    }
}

impl Bench {
    /// `prepare` sees the computer before the service starts.
    pub fn with(loaded: Loaded, prepare: impl FnOnce(&Mac)) -> Self {
        let mac = Mac::default();
        mac.pass(10_000_000);
        mac.plug(APPLE, "Magic Keyboard", false);
        mac.plug(PC, "USB Keyboard", true);
        prepare(&mac);
        let board: &'static Board = Box::leak(Box::default());
        let os = MacOs::new(mac.clone(), Arc::clone(&mac.front), board);
        let (desk, orders) = Desk::new(os.waker());
        let service = Service::new(os, Unwatched, orders, setup(loaded)).unwrap();
        let mut bench = Self {
            mac,
            board,
            desk,
            service,
        };
        bench.turn();
        bench
    }

    pub fn with_text(text: &str) -> Self {
        Self::with(read(text), |_| {})
    }

    pub fn new(rules: &str) -> Self {
        Self::with_text(&format!("{RULES}{rules}"))
    }

    pub fn turn(&mut self) {
        for _ in 0..4 {
            assert_eq!(self.service.turn().unwrap(), None);
        }
    }

    pub fn key(&mut self, name: &str, down: bool) {
        self.key_on(APPLE, name, down);
    }

    pub fn key_on(&mut self, keyboard: u64, name: &str, down: bool) {
        self.mac.key(keyboard, place(name), down);
        self.turn();
    }

    pub fn tap(&mut self, name: &str) {
        self.key(name, true);
        self.key(name, false);
    }

    pub fn pass(&mut self, time: u64) {
        self.mac.pass(time);
        self.turn();
    }

    pub fn order(&mut self, order: Order) {
        self.desk.give(order);
        self.turn();
    }

    pub fn status(&mut self) -> Status {
        let (reply, answer) = std::sync::mpsc::channel();
        self.order(Order::Status(reply));
        answer.recv().unwrap()
    }

    pub fn typed(&self) -> String {
        self.mac.text()
    }

    /// Everything is up, for the programs and for the watchdog.
    pub fn is_clean(&self) -> bool {
        self.mac.held().is_empty() && self.board.held().is_empty()
    }
}
