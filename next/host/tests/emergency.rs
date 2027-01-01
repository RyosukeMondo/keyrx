//! The emergency keys, whatever the profile says.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use std::sync::mpsc::{channel, Sender};

use common::{key, profile, setup, Bench};
use keyrx_engine::Micros;
use keyrx_host::beat::{Beat, Sign};
use keyrx_host::fake::Computer;
use keyrx_host::orders::{Desk, Order, Profile, ReloadGuard};
use keyrx_host::os::{KeyboardId, Signal, State};
use keyrx_host::protocol::Mode;
use keyrx_host::trial::Block;
use keyrx_host::{Os, Service};

/// Takes the emergency keys away, as far as a configuration can.
const HOSTILE: &str = "Escape = \"A\"\nLCtrl = \"B\"\nRCtrl = \"C\"";

fn ab() -> Bench {
    Bench::new(Some(profile("ab", r#"A = "B""#)))
}

fn before_read(b: &mut Bench) -> Option<ReloadGuard> {
    let (reply, answer) = channel();
    b.give(Order::BeforeReload(None, reply));
    answer.recv_timeout(common::LIMIT).unwrap()
}

fn after_read(b: &mut Bench, guard: ReloadGuard) -> Option<Profile> {
    let (reply, answer) = channel();
    b.give(Order::Reload(guard, profile("ab", r#"A = "C""#), reply));
    answer.recv_timeout(common::LIMIT).unwrap()
}

#[test]
fn two_loads_in_one_millisecond_do_not_share_a_generation() {
    let first = profile("ab", r#"A = "B""#);
    let loaded_ms = first.loaded.loaded_ms;
    let mut b = Bench::new(Some(first.clone()));
    let guard = before_read(&mut b).unwrap();
    let stale = before_read(&mut b).unwrap();
    let (reply, answer) = channel();
    b.give(Order::Reload(guard, first, reply));
    let applied = answer.recv_timeout(common::LIMIT).unwrap().unwrap();
    assert!(applied.loaded.loaded_ms > loaded_ms);
    assert!(after_read(&mut b, stale).is_none());
}

#[test]
fn a_reload_cannot_undo_an_emergency_during_the_read() {
    let mut b = ab();
    let k = b.plug("kbd");
    let guard = before_read(&mut b).unwrap();
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(k, name, true);
    }
    assert!(after_read(&mut b, guard).is_none());
    assert!(before_read(&mut b).is_none());
    assert_eq!(b.status().mode, Mode::Emergency);
    assert!(!b.computer.is_taken(k));
}

#[test]
fn even_a_pause_that_ended_during_the_read_stops_the_reload() {
    let mut b = ab();
    let guard = before_read(&mut b).unwrap();
    b.give(Order::Pause);
    assert!(before_read(&mut b).is_none());
    b.give(Order::Resume);
    assert!(after_read(&mut b, guard).is_none());
    let fresh = before_read(&mut b).unwrap();
    assert!(after_read(&mut b, fresh).is_some());
}

#[test]
fn a_reload_never_replaces_or_keeps_a_competing_trial() {
    let mut b = ab();
    let guard = before_read(&mut b).unwrap();
    let another = before_read(&mut b).unwrap();
    let _news = b.try_out(profile("ab", r#"A = "D""#), 7);
    assert!(before_read(&mut b).is_none());
    assert!(after_read(&mut b, guard).is_none());
    assert!(b.status().running.unwrap().on_trial);
    b.give(Order::Gone(7));
    assert!(after_read(&mut b, another).is_none());
    let k = b.plug("kbd");
    b.key(k, "A", true);
    assert_eq!(b.typed(), "+B");
}

#[test]
fn emergency_keys_beat_a_hostile_profile() {
    let mut b = Bench::new(Some(profile("hostile", HOSTILE)));
    let k = b.plug("kbd");
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(k, name, true);
    }
    assert!(!b.computer.is_taken(k));
    assert_eq!(b.typed(), "+B +C -C -B", "and nothing stays down");
    assert_eq!(b.status().mode, Mode::Emergency);
    for name in ["LCtrl", "RCtrl", "Escape"] {
        b.key(k, name, false);
    }
    b.typed();
    b.key(k, "Escape", true);
    assert_eq!(b.typed(), "+Escape");
    b.key(k, "Escape", false);
    b.give(Order::Resume);
    assert!(b.computer.is_taken(k));
}

#[test]
fn escape_held_alone_works_too() {
    let mut b = Bench::new(Some(profile("hostile", HOSTILE)));
    let k = b.plug("kbd");
    b.key(k, "Escape", true);
    b.pass(4_999_000);
    assert!(b.computer.is_taken(k), "games ask for up to three seconds");
    b.pass(1_000);
    assert!(!b.computer.is_taken(k));
    assert_eq!(b.typed(), "+A -A");
    let notes = b.status().notes;
    assert!(notes[0].contains("emergency"), "{notes:?}");
    b.give(Order::Resume);
    assert_eq!(b.status().notes, Vec::<String>::new());
}

/// The computer is so busy that the release is there before the service runs.
#[test]
fn escape_counts_by_how_long_it_was_held_not_by_when_it_is_read() {
    for (held, expected) in [(4_999, Mode::Remapping), (5_001, Mode::Emergency)] {
        let mut b = ab();
        let k = b.plug("kbd");
        b.key(k, "Escape", true);
        b.computer.pass(held * 1000);
        b.computer.key(k, key("Escape"), false);
        b.computer.pass(700_000);
        b.turn();
        assert_eq!(b.status().mode, expected, "{held} ms");
        assert_eq!(b.typed(), "+Escape -Escape", "{held} ms");
    }
}

/// Something lies on another keyboard, on a key that has no name in keyrx.
#[test]
fn escape_works_while_a_nameless_key_repeats() {
    let mut b = ab();
    let (k, other) = (b.plug("kbd"), b.plug("two"));
    let say = |b: &mut Bench, state| {
        b.computer
            .other(other, Signal::Unnamed { code: 700, state });
        b.turn();
    };
    say(&mut b, State::Down);
    b.key(k, "Escape", true);
    for _ in 0..49 {
        b.pass(100_000);
        say(&mut b, State::Repeat);
    }
    say(&mut b, State::Up);
    assert_eq!(b.status().mode, Mode::Remapping);
    b.pass(100_000);
    assert_eq!(b.status().mode, Mode::Emergency);
    b.key(k, "Escape", false);
    // Pressing one is typing, as with any other key.
    b.give(Order::Resume);
    b.key(k, "Escape", true);
    say(&mut b, State::Down);
    b.pass(6_000_000);
    assert_eq!(b.status().mode, Mode::Remapping);
}

#[test]
fn escape_works_with_a_stuck_key_but_not_while_typing() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "C", true);
    b.key(k, "Escape", true);
    b.pass(5_000_000);
    assert_eq!(b.status().mode, Mode::Emergency);
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "Escape", true);
    b.pass(4_000_000);
    b.key(k, "C", true);
    b.key(k, "C", false);
    b.pass(10_000_000);
    assert_eq!(b.status().mode, Mode::Remapping);
}

/// A watchdog that looks at the keyboard whenever it hears something.
struct Watchdog(Computer, Sender<(Option<Block>, bool)>);

impl Beat for Watchdog {
    fn beat(&mut self, _: Micros, sign: Sign) -> bool {
        self.1
            .send((sign.block, self.0.is_taken(KeyboardId(0))))
            .is_ok()
    }

    fn next(&self) -> Micros {
        Micros::MAX
    }
}

/// From the moment the keyboard is free the process can end, and the next one
/// must not take the keyboard again.
#[test]
fn the_watchdog_knows_before_the_keyboard_is_free() {
    for on_trial in [false, true] {
        let computer = Computer::stepped();
        let (desk, orders) = Desk::new(computer.waker());
        let (tell, heard) = channel();
        let watchdog = Watchdog(computer.clone(), tell);
        let setup = setup(Some(profile("ab", r#"A = "B""#)));
        let mut service = Service::new(computer.clone(), watchdog, orders, setup).unwrap();
        let k = computer.plug(&["kbd"]);
        if on_trial {
            desk.give(Order::Use {
                profile: profile("new", r#"A = "C""#),
                owner: 1,
                tell: Box::new(drop),
            });
        }
        for _ in 0..3 {
            service.turn().unwrap();
        }
        heard.try_iter().for_each(drop);
        for name in ["LCtrl", "RCtrl", "Escape"] {
            assert!(computer.is_taken(k));
            heard.try_iter().for_each(|h| assert_eq!(h, (None, true)));
            computer.key(k, key(name), true);
            service.turn().unwrap();
        }
        service.turn().unwrap();
        let heard: Vec<_> = heard.try_iter().collect();
        let emergency = Some(Block::Emergency);
        let expected = [(None, true), (emergency, true), (emergency, false)];
        assert_eq!(heard, expected, "on trial: {on_trial}");
    }
}

/// If it crashes in a trial, the next process has to know of a pause.
#[test]
fn the_watchdog_hears_of_a_pause_in_a_trial() {
    let computer = Computer::stepped();
    let (desk, orders) = Desk::new(computer.waker());
    let (tell, heard) = channel();
    let watchdog = Watchdog(computer.clone(), tell);
    let setup = setup(Some(profile("ab", r#"A = "B""#)));
    let mut service = Service::new(computer.clone(), watchdog, orders, setup).unwrap();
    computer.plug(&["kbd"]);
    desk.give(Order::Use {
        profile: profile("new", r#"A = "C""#),
        owner: 1,
        tell: Box::new(drop),
    });
    for (order, block) in [(Order::Pause, Some(Block::Paused)), (Order::Resume, None)] {
        desk.give(order);
        for _ in 0..3 {
            service.turn().unwrap();
        }
        assert_eq!(heard.try_iter().last().map(|(block, _)| block), Some(block));
    }
}

/// Typed so fast, or on so busy a computer, that all of it is read at once.
#[test]
fn what_is_read_together_with_the_emergency_keys_is_typed_plain() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "A", true);
    let tap = |b: &Bench, name: &str| {
        b.computer.key(k, key(name), true);
        b.computer.key(k, key(name), false);
    };
    b.computer.key(k, key("LCtrl"), true);
    b.computer.key(k, key("RCtrl"), true);
    tap(&b, "Escape");
    b.computer.key(k, key("A"), false);
    tap(&b, "A");
    b.computer.key(k, key("C"), true);
    b.turn();
    assert_eq!(b.typed(), "+B +LCtrl +RCtrl -RCtrl -LCtrl -B +A -A +C -C");
    assert_eq!(b.status().mode, Mode::Emergency);
}

#[test]
fn what_is_read_after_five_seconds_of_escape_is_typed_plain() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "Escape", true);
    b.computer.pass(5_100_000);
    b.computer.key(k, key("A"), true);
    b.computer.key(k, key("A"), false);
    b.turn();
    assert_eq!(b.typed(), "+Escape -Escape +A -A");
    assert_eq!(b.status().mode, Mode::Emergency);
}

#[test]
fn pulling_out_another_keyboard_does_not_end_the_wait() {
    let mut b = ab();
    let (k, two) = (b.plug("kbd"), b.plug("two"));
    b.key(two, "C", true);
    b.key(k, "Escape", true);
    b.pass(1_000_000);
    b.computer.unplug(two);
    b.turn();
    b.pass(4_000_000);
    assert_eq!(b.status().mode, Mode::Emergency);
}

#[test]
fn keys_of_a_keyboard_that_is_gone_do_not_count() {
    let mut b = ab();
    let (k, two) = (b.plug("kbd"), b.plug("two"));
    b.key(two, "LCtrl", true);
    b.key(two, "RCtrl", true);
    b.computer.unplug(two);
    b.turn();
    b.key(k, "Escape", true);
    assert_eq!(b.status().mode, Mode::Remapping);
}

fn recovery_read(b: &mut Bench, revision: u64) -> Option<ReloadGuard> {
    let (reply, answer) = channel();
    b.give(Order::BeforeReload(Some(revision), reply));
    answer.recv_timeout(common::LIMIT).unwrap()
}

#[test]
fn explicit_recovery_reloads_before_resuming_and_cannot_be_replayed() {
    for block in [Block::Paused, Block::Emergency, Block::Crashes] {
        let mut b = Bench::with(Some(profile("ab", r#"A = "B""#)), |s| s.block = Some(block));
        let k = b.plug("kbd");
        let stop = b.status().recovery.unwrap();
        assert!(before_read(&mut b).is_none());
        let guard = recovery_read(&mut b, stop).unwrap();
        assert!(after_read(&mut b, guard).is_some());
        assert_eq!(b.status().mode, Mode::Remapping);
        assert!(b.computer.is_taken(k));
        b.key(k, "A", true);
        assert_eq!(b.typed(), "+C");
        b.key(k, "A", false);
        b.give(Order::Pause);
        assert!(recovery_read(&mut b, stop).is_none());
        assert_eq!(b.status().mode, Mode::Paused);
    }
}

#[test]
fn a_new_stop_or_another_remapper_wins_during_recovery() {
    let mut b = ab();
    b.give(Order::Pause);
    let stop = b.status().recovery.unwrap();
    let guard = recovery_read(&mut b, stop).unwrap();
    b.give(Order::Pause);
    assert!(after_read(&mut b, guard).is_none());
    assert!(recovery_read(&mut b, stop).is_none());
    let current = b.status().recovery.unwrap();
    let guard = recovery_read(&mut b, current).unwrap();
    b.give(Order::OtherRemappers(vec!["yamy".into()]));
    assert!(b.status().recovery.is_none());
    assert!(after_read(&mut b, guard).is_none());
    assert_eq!(b.status().mode, Mode::Paused);
}
