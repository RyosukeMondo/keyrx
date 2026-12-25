//! The whole service on a pretend Windows.
#![allow(dead_code)]

use std::sync::Arc;

use keyrx_engine::Key;
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::load::{Loader, ProfileFiles};
use keyrx_host::orders::{Desk, Order, Profile};
use keyrx_host::others::Others;
use keyrx_host::protocol::Status;
use keyrx_host::{Os, Service, Setup};
use keyrx_os_windows::board::Board;
use keyrx_os_windows::drivers::Seen;
use keyrx_os_windows::fake::Pc;
use keyrx_os_windows::keys::Place;
use keyrx_os_windows::os::Windows;

pub const RULES: &str = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n";
pub const SPACE: &str = r#"Space = { tap = "Space", hold = "LCtrl", after = 200 }"#;

pub struct Bench {
    pub pc: Pc,
    pub board: &'static Board,
    pub desk: Desk,
    pub service: Service<Windows<Pc>, Unwatched>,
}

pub fn place(name: &str) -> Place {
    Place::of_key(Key::from_name(name).unwrap()).unwrap()
}

impl Bench {
    pub fn with_text(text: &str) -> Self {
        Self::with(text, Seen::default())
    }

    /// `seen`: what the drivers say.
    pub fn with(text: &str, seen: Seen) -> Self {
        let pc = Pc::default();
        pc.pass(10_000_000);
        let board: &'static Board = Box::leak(Box::default());
        let front = Arc::clone(&pc.front);
        let os = Windows::new(pc.clone(), front, board, seen);
        let (desk, orders) = Desk::new(os.waker());
        let setup = Setup {
            choice: Choice::All,
            profile: Some(Profile {
                name: "test".into(),
                loaded: ProfileFiles::in_this_process().read_plain(text).unwrap(),
            }),
            trial: 15_000_000,
            crashes: 0,
            block: None,
            notes: Vec::new(),
            why_blocked: Vec::new(),
            record_without_session: false,
            others: Others::default(),
        };
        let service = Service::new(os, Unwatched, orders, setup).unwrap();
        let mut bench = Self {
            pc,
            board,
            desk,
            service,
        };
        bench.turn();
        bench
    }

    pub fn new(rules: &str) -> Self {
        Self::with_text(&format!("{RULES}{rules}"))
    }

    pub fn turn(&mut self) {
        for _ in 0..3 {
            assert_eq!(self.service.turn().unwrap(), None);
        }
    }

    pub fn key(&mut self, name: &str, down: bool) {
        self.pc.key(place(name), down);
        self.turn();
    }

    pub fn pass(&mut self, time: u64) {
        self.pc.pass(time);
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
        let typed = self.pc.typed();
        let word = |(place, down): &(Place, bool)| {
            let name = place.key().and_then(Key::name).unwrap_or("?");
            format!("{}{name}", if *down { '+' } else { '-' })
        };
        typed.iter().map(word).collect::<Vec<_>>().join(" ")
    }
}
