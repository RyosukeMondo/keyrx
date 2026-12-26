//! Rules for one program: who may say which one is in front, and for how long.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use common::{key, profile, profile_text, Bench, LIMIT};
use keyrx_host::in_front::{watch, Eye, Seen, Where, AGAIN};
use keyrx_host::orders::{InFront, Order};
use keyrx_host::os::KeyboardId;
use keyrx_host::protocol::Reason;

const SECOND: u64 = 1_000_000;
const RULES: &str = r#"version = 1
[[keyboard]]
match = "*"
[keyboard.keys]
A = "B"
[[keyboard.when]]
app = "game"
[keyboard.when.keys]
A = "C"
[[keyboard.when]]
app = "!editor"
[keyboard.when.keys]
D = "E"
"#;

fn bench() -> (Bench, KeyboardId) {
    let mut b = Bench::new(Some(profile_text("x", RULES)));
    let k = b.plug("kbd");
    (b, k)
}

type Taken = Receiver<Result<(), String>>;

fn order(now: InFront, owner: u64) -> (Order, Taken) {
    let (reply, answer) = channel();
    let program = format!("program {owner}");
    let order = Order::App {
        now,
        owner,
        program,
        reply,
    };
    (order, answer)
}

/// Whether the service takes it from this source.
fn say(b: &mut Bench, owner: u64, seen: Seen) -> bool {
    let (order, answer) = order(seen.into(), owner);
    b.give(order);
    answer.recv_timeout(LIMIT).unwrap().is_ok()
}

fn program(name: &str) -> Seen {
    Seen::Program(name.into())
}

fn tap(b: &mut Bench, k: KeyboardId) -> String {
    tap_key(b, k, "A")
}

fn tap_key(b: &mut Bench, k: KeyboardId, name: &str) -> String {
    b.key(k, name, true);
    b.key(k, name, false);
    b.typed()
}

fn because(b: &mut Bench) -> Option<String> {
    b.status().app_rules_off.map(|off| off.because)
}

#[test]
fn only_one_source_at_a_time() {
    let (mut b, k) = bench();
    assert!(say(&mut b, 1, program("editor")));
    assert_eq!(tap(&mut b, k), "+B -B");
    assert!(say(&mut b, 1, program("game")));
    assert_eq!(tap(&mut b, k), "+C -C");
    assert!(!say(&mut b, 2, program("editor")));
    b.give(Order::Gone(2));
    assert_eq!(tap(&mut b, k), "+C -C", "only its owner ends it");
    b.give(Order::Gone(1));
    assert_eq!(tap(&mut b, k), "+B -B", "off with its source");
    assert!(because(&mut b).unwrap().contains("has ended"));
    assert!(say(&mut b, 2, program("game")));
    assert_eq!(tap(&mut b, k), "+C -C");
}

#[test]
fn a_silent_source_counts_for_ten_seconds() {
    let (mut b, k) = bench();
    say(&mut b, 1, program("game"));
    b.pass(9 * SECOND);
    assert_eq!(tap(&mut b, k), "+C -C");
    say(&mut b, 1, program("game"));
    b.pass(9 * SECOND);
    assert_eq!(tap(&mut b, k), "+C -C", "said again");
    assert_eq!(because(&mut b), None);
    b.pass(SECOND);
    assert_eq!(tap(&mut b, k), "+B -B");
    assert!(because(&mut b).unwrap().contains("does not answer"));
    assert!(say(&mut b, 2, program("game")), "another can take over");
    assert_eq!(tap(&mut b, k), "+C -C");
    // Three words can get lost before the time is over.
    assert!(3 * AGAIN < Duration::from_secs(10));
}

#[test]
fn the_reason_of_the_source_is_in_the_status() {
    let mut b = Bench::with(Some(profile_text("x", RULES)), |_| {});
    b.plug("kbd");
    assert!(because(&mut b).unwrap().contains("does not run"));
    say(
        &mut b,
        1,
        Seen::Unknown(Reason::other("GNOME does\nnot tell")),
    );
    let off = b.status().app_rules_off.unwrap();
    assert_eq!(off.because, "GNOME doesnot tell");
    // The one for all programs but some is off, too.
    assert_eq!(off.rules, 2);
    assert_eq!(
        off.places.iter().map(|p| p.line).collect::<Vec<_>>(),
        [9, 13]
    );
    let notes = b.status().notes.join("\n");
    assert!(notes.contains("GNOME doesnot tell"), "{notes}");
    assert!(
        notes.contains("the 2 rules that ask for it are off (the kept copy, lines 9 to 13)"),
        "{notes}"
    );
    // No window in front is something that is known.
    say(&mut b, 1, Seen::Nothing);
    assert_eq!(because(&mut b), None);
}

/// It may not act where nobody knows that it is allowed.
#[test]
fn a_rule_for_all_programs_but_some_waits_until_it_is_known() {
    let (mut b, k) = bench();
    let d = |b: &mut Bench| tap_key(b, k, "D");
    assert_eq!(d(&mut b), "+D -D", "nobody has told it yet");
    for (seen, typed) in [
        (program("game"), "+E -E"),
        (program("editor"), "+D -D"),
        (Seen::Nothing, "+E -E"),
        (Seen::Unknown(Reason::DesktopSilent), "+D -D"),
        (Seen::Nothing, "+E -E"),
        // A window that does not say whose it is could be the editor.
        (program(""), "+D -D"),
    ] {
        say(&mut b, 1, seen.clone());
        assert_eq!(d(&mut b), typed, "{seen:?}");
    }
    let reason = b.status().app_rules_off.unwrap().reason;
    assert_eq!(reason, Reason::ProgramWithoutName);
    say(&mut b, 1, program("game"));
    assert_eq!(d(&mut b), "+E -E");
    // Other rules begin with what is known, too.
    b.pass(10 * SECOND);
    assert_eq!(d(&mut b), "+D -D", "its source is silent");
}

#[test]
fn nothing_is_said_about_it_without_such_rules() {
    let mut b = Bench::new(Some(profile("ab", r#"A = "B""#)));
    b.plug("kbd");
    say(&mut b, 1, Seen::Unknown(Reason::GnomeWayland));
    assert_eq!(because(&mut b), None);
    assert!(b.status().notes.is_empty());
}

#[test]
fn with_a_reason_no_name_counts() {
    let (mut b, k) = bench();
    let both = InFront {
        names: vec!["game".into()],
        because: Some(Reason::other("not sure")),
    };
    b.give(order(both, 1).0);
    assert_eq!(tap(&mut b, k), "+B -B");
}

#[test]
fn keys_pressed_before_the_change_belong_to_the_program_before() {
    let (mut b, k) = bench();
    say(&mut b, 1, program("game"));
    b.computer.key(k, key("A"), true);
    b.desk.give(order(program("editor").into(), 1).0);
    b.turn();
    b.key(k, "A", false);
    assert_eq!(b.typed(), "+C -C");
    assert_eq!(tap(&mut b, k), "+B -B");
}

/// A program that repeats itself keeps the place, so the user has to be able to
/// find it.
#[test]
fn the_source_is_named_to_the_user_and_to_the_others() {
    let (mut b, _) = bench();
    let from = |b: &mut Bench| b.status().in_front_from;
    assert_eq!(from(&mut b), None);
    say(&mut b, 1, program("game"));
    assert_eq!(from(&mut b).as_deref(), Some("program 1"));
    let (other, answer) = order(program("editor").into(), 2);
    b.give(other);
    assert_eq!(
        answer.recv_timeout(LIMIT).unwrap(),
        Err("program 1".to_owned())
    );
    assert_eq!(from(&mut b).as_deref(), Some("program 1"));
    b.pass(10 * SECOND);
    assert_eq!(from(&mut b), None, "it was silent for too long");
}

#[test]
fn a_key_that_is_kept_gets_the_rules_of_where_it_was_pressed() {
    let rules = "version = 1\n[[keyboard]]\n[keyboard.keys]\nEnter = \"B\"\n\
                 [[keyboard.when]]\napp = \"game\"\n[keyboard.when.keys]\nEnter = \"C\"\n";
    let mut b = Bench::new(Some(profile_text("x", rules)));
    let k = b.plug("kbd");
    say(&mut b, 1, program("editor"));
    // While a program waits for the two keys that confirm a recording.
    let _news = b.ask_to_record(7).unwrap();
    b.key(k, "Enter", true);
    say(&mut b, 1, program("game"));
    b.pass(100_000);
    assert_eq!(b.typed(), "", "it is kept");
    b.key(k, "Enter", false);
    assert_eq!(b.typed(), "+B -B");
    assert_eq!(tap_key(&mut b, k, "Enter"), "+C -C");
}

#[test]
fn a_change_wakes_the_service_and_then_it_sleeps() {
    let (mut b, _) = bench();
    say(&mut b, 1, program("game"));
    let now = b.computer.now();
    assert_eq!(b.service.next_wake(), now + 10 * SECOND);
    b.give(Order::Gone(1));
    assert!(b.service.next_wake() > now + 10 * SECOND);
}

struct Script(Vec<Seen>);

impl Eye for Script {
    fn look(&mut self, within: Duration) -> std::io::Result<Seen> {
        assert_eq!(within, AGAIN);
        self.0.pop().ok_or_else(|| std::io::ErrorKind::Other.into())
    }
}

#[test]
fn it_watches_until_the_desktop_is_gone() {
    let mut said = Vec::new();
    let mut eye = Script(vec![Seen::Nothing, program("x"), program("x")]);
    let end = watch(&mut eye, |seen| {
        said.push(seen);
        true
    });
    assert!(end.is_err());
    assert_eq!(said, [program("x"), program("x"), Seen::Nothing]);
}

#[test]
fn every_place_says_why_nothing_is_known_yet() {
    let open = |_| Err(Reason::DesktopSilent);
    assert!(Where::Apart(open).before() == Reason::AppsNotRunning);
    assert!(Where::Inside(open).before() == Reason::NotAskedYet);
    assert_eq!(Where::Nowhere("no").before(), Reason::other("no"));
}
