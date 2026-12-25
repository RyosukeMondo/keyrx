//! The whole service on a pretend Windows: what the programs get.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::sync::Arc;

use keyrx_engine::Key;
use keyrx_host::beat::Unwatched;
use keyrx_host::choice::Choice;
use keyrx_host::load::{Loader, ProfileFiles};
use keyrx_host::orders::{Desk, Order, Profile};
use keyrx_host::others::Others;
use keyrx_host::protocol::{Mode, Status};
use keyrx_host::{Os, Service, Setup};
use keyrx_os_windows::board::Board;
use keyrx_os_windows::fake::Pc;
use keyrx_os_windows::keys::Place;
use keyrx_os_windows::marks::NoDriver;
use keyrx_os_windows::os::Windows;

const RULES: &str = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n";
const SPACE: &str = r#"Space = { tap = "Space", hold = "LCtrl", after = 200 }"#;

struct Bench {
    pc: Pc,
    board: &'static Board,
    desk: Desk,
    service: Service<Windows<Pc>, Unwatched>,
}

fn place(name: &str) -> Place {
    Place::of_key(Key::from_name(name).unwrap()).unwrap()
}

impl Bench {
    fn with_text(text: &str) -> Self {
        let pc = Pc::default();
        pc.pass(10_000_000);
        let board: &'static Board = Box::leak(Box::default());
        let front = Arc::clone(&pc.front);
        let os = Windows::new(pc.clone(), front, board, Box::new(NoDriver));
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

    fn new(rules: &str) -> Self {
        Self::with_text(&format!("{RULES}{rules}"))
    }

    fn turn(&mut self) {
        for _ in 0..3 {
            assert_eq!(self.service.turn().unwrap(), None);
        }
    }

    fn key(&mut self, name: &str, down: bool) {
        self.pc.key(place(name), down);
        self.turn();
    }

    fn pass(&mut self, time: u64) {
        self.pc.pass(time);
        self.turn();
    }

    fn order(&mut self, order: Order) {
        self.desk.give(order);
        self.turn();
    }

    fn status(&mut self) -> Status {
        let (reply, answer) = std::sync::mpsc::channel();
        self.order(Order::Status(reply));
        answer.recv().unwrap()
    }

    fn typed(&self) -> String {
        let typed = self.pc.typed();
        let word = |(place, down): &(Place, bool)| {
            let name = place.key().and_then(Key::name).unwrap_or("?");
            format!("{}{name}", if *down { '+' } else { '-' })
        };
        typed.iter().map(word).collect::<Vec<_>>().join(" ")
    }
}

#[test]
fn rules_apply_and_the_original_key_is_not_seen() {
    let mut b = Bench::new(r#"A = "B""#);
    for name in ["A", "C"] {
        b.key(name, true);
        b.key(name, false);
    }
    assert_eq!(b.typed(), "+B -B +C -C");
}

#[test]
fn it_repeats_what_was_sent_not_what_was_pressed() {
    let mut b = Bench::new(r#"A = "B""#);
    b.key("A", true);
    b.pass(500_000);
    b.key("A", true);
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B +B +B -B");
}

/// Everything happened before the loop got to run.
#[test]
fn a_late_loop_keeps_the_order() {
    let mut b = Bench::new(r#"A = "B""#);
    for (name, down) in [("C", true), ("C", true), ("A", true), ("A", true)] {
        b.pc.key(place(name), down);
    }
    b.pc.key(place("C"), false);
    b.turn();
    b.turn();
    assert_eq!(b.typed(), "+C +C +B +B -C");
}

#[test]
fn a_tap_hold_key_works_by_when_keys_were_pressed() {
    let mut b = Bench::new(SPACE);
    b.key("Space", true);
    b.pc.pass(150_000);
    b.pc.key(place("Space"), false);
    b.pass(100_000);
    assert_eq!(b.typed(), "+Space -Space");
    b.key("Space", true);
    b.pass(200_000);
    b.key("C", true);
    assert_eq!(b.typed(), "+LCtrl +C");
}

#[test]
fn a_key_pressed_before_the_start_gets_its_release() {
    let mut b = Bench::new(r#"LShift = "X""#);
    b.order(Order::Pause);
    assert!(!b.pc.is_hooked(), "no hook while it is not needed");
    b.key("LShift", true);
    b.order(Order::Resume);
    assert!(b.pc.is_hooked());
    b.key("LShift", false);
    assert_eq!(b.typed(), "+LShift -LShift");
    b.key("LShift", true);
    assert_eq!(b.typed(), "+X");
}

#[test]
fn a_pause_releases_everything_and_the_hook_goes() {
    let mut b = Bench::new(r#"CapsLock = "LCtrl""#);
    b.key("CapsLock", true);
    assert_eq!(b.board.held(), [place("LCtrl")], "the watchdog can see it");
    b.order(Order::Pause);
    assert_eq!(b.typed(), "+LCtrl -LCtrl");
    assert!(b.pc.is_hooked(), "the release of CapsLock is still ours");
    b.key("CapsLock", false);
    assert_eq!(b.typed(), "");
    assert!(!b.pc.is_hooked());
}

#[test]
fn the_emergency_keys_give_the_plain_keyboard_back() {
    let mut b = Bench::new("LCtrl = \"B\"\nRCtrl = \"C\"\nEscape = \"A\"");
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(name, true);
    }
    assert_eq!(b.typed(), "+B +C -C -B");
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(name, false);
    }
    assert!(b.pc.held().is_empty() && !b.pc.is_hooked());
    b.key("Escape", true);
    assert_eq!(b.typed(), "+Escape");
}

#[test]
fn nothing_stays_down_behind_a_lock_screen() {
    let mut b = Bench::new("CapsLock = \"LMeta\"");
    b.key("CapsLock", true);
    b.key("LShift", true);
    b.pc.lock(true);
    b.turn();
    assert_eq!(b.pc.held(), [place("LMeta"), place("LShift")]);
    // The hand lets go where nobody sees it.
    b.pc.lock(false);
    b.turn();
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
    b.typed();
    b.key("CapsLock", true);
    b.key("CapsLock", false);
    assert_eq!(b.typed(), "+LMeta -LMeta", "and the rules are back");
}

#[test]
fn nothing_stays_down_behind_a_window_of_an_administrator() {
    let mut b = Bench::new("CapsLock = \"LCtrl\"");
    b.key("CapsLock", true);
    b.pc.elevated(true);
    b.turn();
    assert_eq!(b.pc.held(), [place("LCtrl")], "Windows dropped the release");
    b.key("X", true);
    b.key("X", false);
    b.pc.elevated(false);
    b.turn();
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
}

#[test]
fn altgr_works_with_and_without_a_rule() {
    let mut b = Bench::new(r#"B = "RAlt""#);
    b.key("RAlt", true);
    b.key("RAlt", false);
    assert_eq!(b.typed(), "+LCtrl +RAlt -LCtrl -RAlt", "one Ctrl, not two");
    b.key("B", true);
    b.key("B", false);
    assert_eq!(b.typed(), "+LCtrl +RAlt -LCtrl -RAlt");
    assert!(b.pc.held().is_empty());
    let mut b = Bench::new(r#"RAlt = "B""#);
    b.key("RAlt", true);
    b.key("RAlt", false);
    assert_eq!(b.typed(), "+B -B", "the made-up Ctrl is gone");
}

#[test]
fn rules_for_one_keyboard_are_off_and_the_others_work() {
    let one = "[[keyboard]]\nmatch = \"Keypad*\"\n[keyboard.keys]\nA = \"C\"\n";
    let all = "[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nB = \"D\"\n";
    let mut b = Bench::with_text(&format!("version = 1\n{one}{all}"));
    for name in ["A", "B"] {
        b.key(name, true);
        b.key(name, false);
    }
    assert_eq!(b.typed(), "+A -A +D -D");
    let status = b.status();
    let off = &status.rules_off[0];
    assert_eq!((off.pattern.as_str(), off.rules), ("Keypad*", 1));
    assert_eq!(off.places[0].line, 5);
    assert!(off.because.contains("driver"), "{}", off.because);
    let said = status.notes.iter().any(|n| n.contains("line 5"));
    assert!(said, "{:?}", status.notes);
    let mut b = Bench::with_text(&format!("version = 1\n{one}"));
    assert!(!b.pc.is_hooked(), "nothing to do, so nothing is taken");
    b.key("A", true);
    assert_eq!(b.typed(), "+A");
}

#[test]
fn keys_without_a_name_pass_as_they_are() {
    let mut b = Bench::new(r#"A = "B""#);
    let unnamed = Place(0xE06D);
    for down in [true, true, false] {
        b.pc.key(unnamed, down);
        b.turn();
    }
    let expected = [(unnamed, true), (unnamed, true), (unnamed, false)];
    assert_eq!(b.pc.typed(), expected);
}

#[test]
fn a_hook_that_windows_removed_is_set_again() {
    let mut b = Bench::new(r#"A = "B""#);
    b.pc.lose_the_hook();
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+A -A", "plain, but not dead");
    for _ in 0..8 {
        b.pass(500_000);
    }
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B -B");
}

#[test]
fn it_says_that_it_does_not_see_the_keys_of_an_administrator() {
    let mut b = Bench::new(r#"A = "B""#);
    let says = |b: &mut Bench| b.status().notes.iter().any(|n| n.contains("administrator"));
    assert!(!says(&mut b));
    b.pc.elevated(true);
    b.turn();
    assert!(says(&mut b));
    b.pc.elevated(false);
    b.turn();
    assert!(!says(&mut b));
}

#[test]
fn it_stands_by_while_another_remapper_runs() {
    let mut b = Bench::new(r#"A = "B""#);
    b.key("A", true);
    b.order(Order::OtherRemappers(vec!["yamy".into()]));
    assert_eq!(b.typed(), "+B -B", "nothing stays down");
    b.key("A", false);
    assert!(!b.pc.is_hooked());
    let status = b.status();
    assert_eq!(status.mode, Mode::StandingBy);
    assert_eq!(status.other_remappers, ["yamy"]);
    assert!(status.notes.iter().any(|n| n.contains("yamy")));
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+A -A");
    // "Use it anyway" counts for this one, not for the next.
    b.order(Order::Resume);
    assert_eq!(b.status().mode, Mode::Remapping);
    b.key("A", true);
    b.key("A", false);
    assert_eq!(b.typed(), "+B -B");
    b.order(Order::OtherRemappers(vec!["kanata".into(), "yamy".into()]));
    assert_eq!(b.status().mode, Mode::StandingBy);
    b.order(Order::OtherRemappers(Vec::new()));
    assert_eq!(b.status().mode, Mode::Remapping);
}
