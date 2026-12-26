//! A recording goes on when the rules change, and every key is explained by the
//! rules that handled it.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;
#[path = "common/running.rs"]
mod running;

use std::time::Duration;

use common::{key, profile, Bench, TRIAL};
use keyrx_engine::Key;
use keyrx_host::orders::{Order, Profile, Stretch};
use keyrx_host::os::KeyboardId;
use keyrx_host::protocol::{Answer, Ask, Body, Changed, FaultKind, Mode};
use keyrx_journal::{replay_until, Recording};
use proptest::prelude::*;
use running::{keys, rules, Running};

const SECOND: u64 = 1_000_000;

fn tap(b: &mut Bench, k: KeyboardId, name: &str) {
    b.key(k, name, true);
    b.key(k, name, false);
}

/// How many events each part has, the latest last.
fn sizes(b: &mut Bench) -> Vec<usize> {
    let all = b.recorded(1).unwrap();
    let parts = all.before.iter().map(|(part, _)| part).chain([&all.now]);
    parts.map(|p| p.recording.events.len()).collect()
}

/// Typed under "one", then in a trial of "two", then under "one" again.
fn a_trial_in_the_middle() -> Running {
    let mut r = Running::new();
    r.profile(
        "one.toml",
        &rules("A = \"B\"\nSpace = { tap = \"Space\", hold = \"LCtrl\", after = 60000 }"),
    );
    r.profile("two.toml", &rules("A = \"C\""));
    r.keep("one");
    r.record();
    assert_eq!(r.tap("A"), keys(&["B"]));
    r.press("Space", true);
    let profile = "two".to_owned();
    let trial = r.ok(Ask::Use { profile });
    assert!(matches!(trial, Answer::Trial { .. }), "{trial:?}");
    r.press("Space", false);
    assert_eq!(r.tap("A"), keys(&["C"]));
    r.tap("Space");
    let Answer::TrialEnded { kept: false, .. } = r.hear() else {
        panic!("it goes on");
    };
    std::thread::sleep(Duration::from_millis(50));
    r
}

#[test]
fn each_key_is_explained_by_the_rules_that_handled_it() {
    let mut r = a_trial_in_the_middle();
    let (all_keys, japanese) = (true, false);
    let why = || Ask::Why { all_keys, japanese };
    let Answer::Why { before, now } = r.ok(why()) else {
        panic!("no why");
    };
    // The trial is over, and what happened in it is still there.
    assert_eq!((now.cards.len(), now.profile.as_deref()), (0, Some("one")));
    assert_eq!(r.tap("A"), keys(&["B"]));
    let Answer::Why { before: again, now } = r.ok(why()) else {
        panic!("no why");
    };
    assert_eq!(before, again);
    let how: Vec<_> = before.iter().map(|b| b.changed).collect();
    assert_eq!(how, [Changed::TrialBegan, Changed::TrialEnded]);
    let (one, two) = (&before[0].part, &before[1].part);
    let sent = [one, two, &now].map(|p| p.cards[0]["sent"][0].clone());
    assert_eq!(sent, ["B", "C", "B"]);
    let names = [one, two, &now].map(|p| p.profile.clone().unwrap());
    assert_eq!(names, ["one", "two", "one"]);
    assert_eq!(one.fingerprint, now.fingerprint);
    assert!(one.begins == 0 && one.begins < two.begins && two.begins < now.begins);
    assert!(before[0].changed_at <= two.begins);

    // It waited when the rules changed; no limit was over.
    let space = &one.cards[1];
    assert_eq!(space["kind"], "undecided");
    assert_eq!(space["because"], "Never decided: the rules changed.");
    let last = one.facts[1].last().unwrap();
    assert_eq!(last["what"], "rules_changed");
    assert_eq!(last["at"], before[0].changed_at);
    let marks = |facts: &[serde_json::Value]| facts.iter().any(|f| f["what"] == "rules_changed");
    assert!(!marks(&one.facts[0]) && !two.facts.iter().any(|f| marks(f)));

    // Its rules can be read although they do not run any more, only here.
    let of = |fingerprint: &str| Ask::RulesOf {
        fingerprint: fingerprint.to_owned(),
    };
    let Answer::Rules { text, blocks, .. } = r.ok(of(&two.fingerprint)) else {
        panic!("no rules");
    };
    let id = two.rules[0].unwrap();
    assert_eq!(
        blocks[id.block].rules[id.rule as usize].place,
        two.places[0]
    );
    assert!(text.contains("\"C\"") && !text.contains("\"B\""), "{text}");
    let body = r.other_client().ask(of(&two.fingerprint)).unwrap().body;
    let Body::Error(fault) = body else {
        panic!("{body:?}")
    };
    assert_eq!(fault.kind, FaultKind::NoProfile);
    let running = r.other_client().ask(of(&now.fingerprint)).unwrap().body;
    assert!(matches!(running, Body::Ok(Answer::Rules { .. })));
}

#[test]
fn each_part_is_saved_and_masked_by_its_own_rules() {
    let mut r = a_trial_in_the_middle();
    let save = |confirmed| Ask::Save {
        all_keys: false,
        confirmed,
    };
    let Answer::Confirm { readable, .. } = r.ok(save(false)) else {
        panic!("it does not ask");
    };
    assert_eq!(readable, ["Space"], "it can type under the first rules");
    let Answer::Saved {
        before,
        recording,
        profile,
        masked: true,
        ..
    } = r.ok(save(true))
    else {
        panic!("not saved");
    };
    // Nothing was typed since the trial, so its part is the latest.
    assert_eq!(profile.as_deref(), Some("two"));
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].profile.as_deref(), Some("one"));
    assert_eq!(before[0].changed, Changed::TrialBegan);
    let typed = |text: &str| -> Vec<String> {
        let events = Recording::from_text(text).unwrap().to_text().unwrap();
        let lines = events.lines().skip(1).map(str::to_owned);
        lines.collect()
    };
    let has = |lines: &[String], name: &str| lines.iter().any(|l| l.contains(name));
    let (one, two) = (typed(&before[0].recording), typed(&recording));
    assert!(has(&one, "\"Space\"") && !has(&one, "\"A\""), "{one:?}");
    // Under those rules it is a key like any other.
    assert!(!has(&two, "\"Space\"") && !has(&two, "\"A\""), "{two:?}");
}

/// The rules of nobody: with the trial goes the keyboard, not the recording.
#[test]
fn a_first_trial_can_be_looked_at_afterwards() {
    let mut b = Bench::new(None);
    let k = b.plug("kbd");
    let _news = b.try_out(profile("new", "A = \"B\""), 7);
    b.record(k);
    tap(&mut b, k, "A");
    b.pass(TRIAL);
    assert_eq!(b.status().mode, Mode::NoProfile);
    assert!(b.status().recording);
    let all = b.recorded(1).unwrap();
    assert_eq!(all.before.len(), 1);
    assert_eq!(all.before[0].1, Changed::TrialEnded);
    assert_eq!(all.before[0].0.profile.as_ref().unwrap().name, "new");
    assert!(all.now.profile.is_none());
}

#[test]
fn what_was_typed_before_is_forgotten_like_the_rest() {
    let started = || {
        let mut b = Bench::new(Some(profile("one", "A = \"B\"")));
        let k = b.plug("kbd");
        b.record(k);
        tap(&mut b, k, "A");
        b.pass(60 * SECOND);
        tap(&mut b, k, "A");
        drop(b.try_out(profile("two", "A = \"C\""), 1));
        b.give(Order::Keep(std::sync::mpsc::channel().0));
        tap(&mut b, k, "A");
        assert_eq!(sizes(&mut b), [4, 2]);
        (b, k)
    };
    // Two minutes, whatever the rules were.
    let (mut b, _) = started();
    b.pass(61 * SECOND);
    assert_eq!(sizes(&mut b), [2, 2]);
    b.pass(60 * SECOND);
    assert_eq!(sizes(&mut b), [0]);

    type End = fn(&mut Bench, KeyboardId);
    let ends: [End; 5] = [
        |b, _| b.give(Order::RecordOff),
        |b, _| b.give(Order::Locked),
        |b, _| b.give(Order::Pause),
        |b, k| b.key(k, "Pause", true),
        |b, _| b.give(Order::Gone(1)),
    ];
    for (at, end) in ends.into_iter().enumerate() {
        let (mut b, k) = started();
        end(&mut b, k);
        assert!(b.recorded(1).is_none(), "end {at}");
        b.give(Order::Resume);
        b.key(k, "Pause", false);
        b.pass(300 * SECOND);
        b.record(k);
        assert_eq!(sizes(&mut b), [0], "end {at}");
    }

    // A program that changes the rules all the time.
    let (mut b, k) = started();
    for _ in 0..20 {
        drop(b.try_out(profile("two", "A = \"C\""), 1));
        tap(&mut b, k, "A");
    }
    assert_eq!(sizes(&mut b), [2; 9]);
}

const KEYS: [&str; 7] = ["A", "S", "J", "K", "Space", "CapsLock", "F1"];

fn profiles() -> [Profile; 2] {
    let one = r#"A = { tap = "A", hold = "LShift", typing = "other_hand", after = 150 }
Space = { tap = "Space", hold_layer = "nav" }
"J+K" = "Escape"
CapsLock = { toggle = "nav" }
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
S = "Left"
"#;
    let two = r#"J = { tap = "J", hold = "RCtrl", pause = 100 }
A = { once = "LMeta" }
Space = "LShift"
F1 = { tap = "F1", hold = "LCtrl" }
"#;
    [profile("one", one), profile("two", two)]
}

#[derive(Clone, Debug)]
enum Act {
    Key(usize, usize, bool, u64),
    Rules(usize),
}

fn act() -> impl Strategy<Value = Act> {
    let time = prop_oneof![1 => Just(0), 4 => 0..90_000u64, 1 => 0..400_000u64];
    prop_oneof![
        12 => (0..2usize, 0..KEYS.len(), any::<bool>(), time)
            .prop_map(|(k, n, press, t)| Act::Key(k, n, press, t)),
        1 => (0..2usize).prop_map(Act::Rules),
    ]
}

/// What `part` says that was sent.
fn told(part: &Stretch) -> Vec<(Key, bool)> {
    let keymap = &part.profile.as_ref().unwrap().loaded.keymap;
    let calls = replay_until(&part.recording, keymap, part.until);
    let sent = calls.iter().flat_map(|call| &call.sent);
    sent.map(|s| (s.key, s.press)).collect()
}

proptest! {
    /// The computer is the judge: each part tells exactly what it got while
    /// those rules applied, no key more and none that was still waiting.
    #[test]
    fn every_part_tells_what_was_really_sent(acts in prop::collection::vec(act(), 1..60)) {
        let mut b = Bench::new(Some(profiles()[0].clone()));
        let ids = ["kbd", "two"].map(|n| b.plug(n));
        b.record(ids[0]);
        drop(b.computer.typed_keys());
        let mut sent = vec![Vec::new()];
        for act in acts {
            match act {
                Act::Key(k, n, press, time) => {
                    // The service sleeps until the key comes.
                    b.computer.pass(time / 3);
                    b.computer.key(ids[k], key(KEYS[n]), press);
                    b.pass(time);
                }
                Act::Rules(to) => {
                    sent.last_mut().unwrap().extend(b.computer.typed_keys());
                    drop(b.try_out(profiles()[to].clone(), 1));
                    b.give(Order::Keep(std::sync::mpsc::channel().0));
                    // Releases by keyrx, not by a rule.
                    let released = b.computer.typed_keys();
                    prop_assert!(released.iter().all(|(_, press)| !press), "{:?}", released);
                    sent.push(Vec::new());
                }
            }
        }
        sent.last_mut().unwrap().extend(b.computer.typed_keys());
        let all = b.recorded(1).unwrap();
        let parts: Vec<_> = all.before.iter().map(|(p, _)| p).chain([&all.now]).collect();
        // A part without a key is not kept, and only the latest nine are.
        let now = sent.pop().unwrap();
        prop_assert_eq!(told(parts.last().unwrap()), now);
        sent.retain(|s| !s.is_empty());
        let mut before: Vec<_> = parts.iter().rev().skip(1).map(|p| told(p)).collect();
        before.retain(|s| !s.is_empty());
        if parts.len() < 9 {
            prop_assert_eq!(before.len(), sent.len());
        }
        let latest: Vec<_> = sent.into_iter().rev().take(before.len()).collect();
        prop_assert_eq!(before, latest);
    }
}
