//! What the app needs from the loop: news and plain keys.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use std::sync::mpsc::{channel, Receiver};

use common::{profile, profile_text, Bench, TRIAL};
use keyrx_host::orders::Order;
use keyrx_host::protocol::{Device, DeviceState, Mode, Status};
use keyrx_host::trial::Block;

fn ab() -> Bench {
    Bench::new(Some(profile("ab", r#"A = "B""#)))
}

fn listen(b: &mut Bench, owner: u64) -> Receiver<Status> {
    let (said, news) = channel();
    let tell = Box::new(move |status| {
        let _ = said.send(status);
    });
    b.give(Order::News { owner, tell });
    news
}

#[test]
fn news_come_after_every_change_and_not_with_every_key() {
    let mut b = ab();
    let news = listen(&mut b, 1);
    let first = news.try_iter().last().unwrap();
    let running = first.running.unwrap();
    assert_eq!((running.rules, running.on_trial), (1, false));
    assert_eq!(first.keyboards_held, 0);
    let k = b.plug("kbd");
    assert_eq!(news.try_iter().last().unwrap().keyboards_held, 1);
    for _ in 0..3 {
        b.key(k, "A", true);
        b.key(k, "A", false);
        b.pass(100_000);
    }
    assert_eq!(news.try_iter().count(), 0, "keys are not news");

    let trial = b.try_out(profile("ac", r#"A = "C""#), 7);
    let tried = news.try_iter().last().unwrap().running.unwrap();
    assert_eq!((tried.profile.as_str(), tried.on_trial), ("ac", true));
    assert_ne!(tried.fingerprint, running.fingerprint);
    b.pass(TRIAL / 2);
    assert_eq!(news.try_iter().count(), 0, "nor is the time that passes");
    b.pass(TRIAL / 2);
    let back = news.try_iter().last().unwrap().running.unwrap();
    assert_eq!(back, running);
    drop(trial);

    b.give(Order::Pause);
    let paused = news.try_iter().last().unwrap();
    assert_eq!((paused.mode, paused.running), (Mode::Paused, None));
    assert_eq!(paused.profile.as_deref(), Some("ab"));
    b.give(Order::Gone(1));
    b.give(Order::Resume);
    let ended = news.recv_timeout(common::LIMIT);
    let nobody = Err(std::sync::mpsc::RecvTimeoutError::Disconnected);
    assert!(ended.is_err() && ended.map(drop) == nobody);
}

#[test]
fn a_listener_hears_what_changes_in_the_round_it_came() {
    let mut b = ab();
    let first = listen(&mut b, 1);
    b.computer.plug(&["kbd"]);
    let second = listen(&mut b, 2);
    for news in [first, second] {
        assert_eq!(news.try_iter().last().unwrap().keyboards_held, 1);
    }
}

#[test]
fn plain_keys_last_as_long_as_their_connection() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "A", true);
    b.give(Order::PlainKeys(true, 1));
    assert_eq!(b.typed(), "+B -B");
    assert!(!b.computer.is_taken(k));
    b.key(k, "A", false);
    b.typed();
    b.key(k, "A", true);
    b.key(k, "A", false);
    assert_eq!(b.typed(), "+A -A");
    let status = b.status();
    assert_eq!((status.mode, status.running), (Mode::PlainKeys, None));

    b.give(Order::PlainKeys(true, 2));
    b.give(Order::PlainKeys(true, 2));
    b.give(Order::Resume);
    b.give(Order::Gone(1));
    assert_eq!(b.status().mode, Mode::PlainKeys, "another still wants it");
    b.give(Order::Gone(2));
    assert!(b.computer.is_taken(k));
    b.give(Order::PlainKeys(true, 3));
    b.give(Order::PlainKeys(false, 3));
    assert!(b.computer.is_taken(k));
}

#[test]
fn plain_keys_are_not_the_pause_of_the_user() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.give(Order::Pause);
    b.give(Order::PlainKeys(true, 1));
    assert_eq!(b.status().mode, Mode::Paused);
    b.give(Order::Gone(1));
    assert_eq!(b.status().mode, Mode::Paused);
    assert!(!b.computer.is_taken(k));
}

#[test]
fn the_loop_checks_the_backup_source_again_after_reading() {
    let mut kept = profile("daily", r#"A = "B""#);
    kept.loaded.from_backup = true;
    kept.loaded.source_file = Some("daily.toml".into());
    let mut b = Bench::new(Some(kept));
    let (reply, guard) = channel();
    b.give(Order::BeforeReload(None, reply));
    let guard = guard.recv_timeout(common::LIMIT).unwrap().unwrap();
    let mut other = profile("daily", r#"A = "C""#);
    other.loaded.path = "profiles/daily.rhai".into();
    other.loaded.source_file = Some("daily.rhai".into());
    let (reply, applied) = channel();
    b.give(Order::Reload(guard, other, reply));
    assert!(applied.recv_timeout(common::LIMIT).unwrap().is_none());
}

fn try_keys(b: &mut Bench, owner: u64) -> bool {
    let (reply, live) = channel();
    b.give(Order::Inspect(reply));
    let profile = live.recv_timeout(common::LIMIT).unwrap().unwrap();
    let (reply, result) = channel();
    b.give(Order::TryKeys {
        expected: profile.name,
        loaded_ms: profile.loaded.loaded_ms,
        owner,
        reply,
    });
    result.recv_timeout(common::LIMIT).unwrap()
}

#[test]
fn trying_keys_leaves_pending_and_active_recordings_alone() {
    let mut b = ab();
    let k = b.plug("kbd");
    let _news = b.ask_to_record(1).unwrap();
    assert!(!try_keys(&mut b, 2));
    assert!(b.status().record_seconds_left.is_some());
    b.confirm(k);
    assert!(!try_keys(&mut b, 2));
    assert!(b.status().recording);
    assert!(b.computer.is_taken(k));
    b.give(Order::RecordOff);
    assert!(try_keys(&mut b, 2));
    assert!(!b.computer.is_taken(k));
    b.give(Order::Gone(2));
    assert!(b.computer.is_taken(k));
}

#[test]
fn trying_keys_cannot_interrupt_a_pause_or_a_profile_trial() {
    let mut b = ab();
    b.give(Order::Pause);
    assert!(!try_keys(&mut b, 2));
    b.give(Order::Resume);
    let _news = b.try_out(profile("ac", r#"A = "C""#), 1);
    assert!(!try_keys(&mut b, 2));
    assert!(b.status().running.unwrap().on_trial);
    b.give(Order::Gone(1));
    assert!(try_keys(&mut b, 2));
    assert!(!try_keys(&mut b, 3));
    b.give(Order::Gone(2));
    assert_eq!(b.status().mode, Mode::Remapping);
}

#[test]
fn what_blocked_it_before_a_crash_blocks_it_again() {
    for (block, mode) in [
        (Block::Paused, Mode::Paused),
        (Block::Emergency, Mode::Emergency),
    ] {
        let ab = profile("ab", r#"A = "B""#);
        let mut b = Bench::with(Some(ab), |s| s.block = Some(block));
        let k = b.plug("kbd");
        assert!(!b.computer.is_taken(k));
        assert_eq!(b.status().mode, mode);
        b.give(Order::Resume);
        assert!(b.computer.is_taken(k));
    }
}

#[test]
fn keyboards_that_come_go_or_are_not_used_are_news() {
    let mut b = ab();
    let news = listen(&mut b, 1);
    news.try_iter().last().unwrap();
    let latest = |news: &Receiver<Status>| {
        let latest = news.try_iter().last().unwrap();
        let one = |d: Device| (d.name, d.state);
        latest.keyboards.into_iter().map(one).collect::<Vec<_>>()
    };
    let is = |name: &str, state| (name.to_owned(), state);
    let other = b.plug("not chosen");
    assert_eq!(latest(&news), [is("not chosen", DeviceState::NotChosen)]);
    b.computer.unplug(other);
    b.turn();
    assert_eq!(latest(&news), []);
    b.plug("kbd");
    assert_eq!(latest(&news), [is("kbd", DeviceState::Held)]);
    let rules = "version = 1\n[[keyboard]]\nmatch = \"two\"\n[keyboard.keys]\nA = \"B\"";
    let _trial = b.try_out(profile_text("two", rules), 1);
    assert_eq!(latest(&news), [is("kbd", DeviceState::Untouched)]);
}

#[test]
fn while_keys_are_plain_the_status_says_which_rules_return() {
    let mut b = ab();
    b.plug("kbd");
    let running = b.status().running.unwrap();
    assert_eq!(b.status().returns, None);
    b.give(Order::PlainKeys(true, 1));
    assert_eq!(b.status().returns, Some(running.clone()));
    // A trial that ends meanwhile.
    let _trial = b.try_out(profile("ac", r#"A = "C""#), 2);
    let tried = b.status().returns.unwrap();
    assert_eq!((tried.profile.as_str(), tried.on_trial), ("ac", true));
    b.pass(TRIAL);
    assert_eq!(b.status().returns, Some(running.clone()));
    b.give(Order::PlainKeys(false, 1));
    let status = b.status();
    assert_eq!((status.running, status.returns), (Some(running), None));
}
