//! The key loop on a pretend computer: what the desktop gets.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use std::sync::mpsc::channel;

use common::{key, profile, profile_text, Bench, TRIAL};
use keyrx_host::choice::Choice;
use keyrx_host::orders::{Order, TrialNews};
use keyrx_host::os::{Signal, State};
use keyrx_host::protocol::{DeviceState, Ended, Mode};
use keyrx_journal::Reveals;

const SPACE: &str = r#"Space = { tap = "Space", hold = "LCtrl", after = 200 }"#;
/// Takes the emergency keys away, as far as a configuration can.
const HOSTILE: &str = "Escape = \"A\"\nLCtrl = \"B\"\nRCtrl = \"C\"";

fn ab() -> Bench {
    Bench::new(Some(profile("ab", r#"A = "B""#)))
}

#[test]
fn rules_apply_and_the_original_key_is_not_seen() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "A", true);
    b.key(k, "A", false);
    b.key(k, "C", true);
    b.key(k, "C", false);
    assert_eq!(b.typed(), "+B -B +C -C");
}

#[test]
fn only_chosen_keyboards_with_rules_are_taken() {
    let text = "version = 1\n[[keyboard]]\nmatch = \"kb*\"\n[keyboard.keys]\nA = \"B\"\n";
    let mut b = Bench::new(Some(profile_text("x", text)));
    let (k, other, two) = (b.plug("kbd"), b.plug("kbd 2"), b.plug("two"));
    assert!(b.computer.is_taken(k));
    assert!(!b.computer.is_taken(other), "not chosen");
    assert!(!b.computer.is_taken(two), "chosen, but no rule is for it");
    let states: Vec<_> = b.devices().into_iter().map(|d| d.state).collect();
    use DeviceState::{Held, NotChosen, Untouched};
    assert_eq!(states, [Held, NotChosen, Untouched]);
    let mut all = Bench::with(Some(profile("ab", r#"A = "B""#)), |s| {
        s.choice = Choice::All
    });
    let other = all.plug("anything");
    assert!(all.computer.is_taken(other));
}

#[test]
fn neither_nor_both_choices_are_refused() {
    let named = ["x".to_owned()];
    assert_eq!(Choice::from_options(&[], false), None);
    assert_eq!(Choice::from_options(&named, true), None);
    assert!(Choice::from_options(&named, false).unwrap().takes("x"));
}

#[test]
fn a_keyboard_with_a_key_down_is_taken_after_its_release() {
    let mut b = ab();
    let k = b.computer.plug(&["kbd"]);
    b.computer.key(k, key("Enter"), true);
    b.turn();
    assert!(!b.computer.is_taken(k));
    assert_eq!(b.devices()[0].state, DeviceState::WaitingForKeysUp);
    b.key(k, "Enter", false);
    assert!(b.computer.is_taken(k));
    assert_eq!(b.typed(), "+Enter -Enter", "the desktop saw both");
}

#[test]
fn a_late_wake_up_decides_by_when_keys_were_pressed() {
    for (held_ms, expected) in [(199, "+Space -Space"), (201, "+LCtrl -LCtrl")] {
        let mut b = Bench::new(Some(profile("x", SPACE)));
        let k = b.plug("kbd");
        b.key(k, "Space", true);
        b.computer.pass(held_ms * 1000);
        b.computer.key(k, key("Space"), false);
        // Only now the service gets to run.
        b.computer.pass(500_000);
        b.turn();
        assert_eq!(b.typed(), expected, "{held_ms} ms");
    }
}

#[test]
fn it_sleeps_until_a_tap_hold_key_is_due() {
    let mut b = Bench::new(Some(profile("x", SPACE)));
    let k = b.plug("kbd");
    assert_eq!(b.service.next_wake(), u64::MAX, "nothing to wait for");
    let at = b.computer.now();
    b.key(k, "Space", true);
    assert_eq!(b.service.next_wake(), at + 200_000);
    b.pass(200_000);
    assert_eq!(b.typed(), "+LCtrl");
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
    b.pass(2_999_000);
    assert!(b.computer.is_taken(k));
    b.pass(1_000);
    assert!(!b.computer.is_taken(k));
    assert_eq!(b.typed(), "+A -A");
}

#[test]
fn a_trial_ends_by_itself() {
    let mut b = ab();
    let k = b.plug("kbd");
    let news = b.try_out(profile("ac", r#"A = "C""#), 1);
    assert_eq!(news.recv().unwrap(), TrialNews::Began { seconds: 15.0 });
    b.key(k, "A", true);
    b.pass(TRIAL - 1);
    assert_eq!(b.status().profile.as_deref(), Some("ac"));
    assert_eq!(b.typed(), "+C");
    b.pass(1);
    assert_eq!(b.typed(), "-C", "what is held is released on the change");
    assert_eq!(news.try_recv().unwrap(), TrialNews::Ended(Ended::Time));
    assert_eq!(b.status().profile.as_deref(), Some("ab"));
    b.key(k, "A", false);
    assert_eq!(b.typed(), "", "its press was for the other profile");
    b.key(k, "A", true);
    assert_eq!(b.typed(), "+B");
}

#[test]
fn a_kept_trial_stays() {
    let mut b = Bench::new(None);
    let k = b.plug("kbd");
    assert_eq!(b.status().mode, Mode::NoProfile);
    assert!(!b.computer.is_taken(k));
    let news = b.try_out(profile("ac", r#"A = "C""#), 1);
    assert!(b.computer.is_taken(k));
    let (reply, kept) = channel();
    b.give(Order::Keep(reply.clone()));
    assert_eq!(kept.recv().unwrap().unwrap().name, "ac");
    assert_eq!(news.iter().nth(1), Some(TrialNews::Ended(Ended::Kept)));
    b.give(Order::Gone(1));
    b.pass(10 * TRIAL);
    assert_eq!(b.status().profile.as_deref(), Some("ac"));
    b.give(Order::Keep(reply));
    assert!(kept.recv().unwrap().is_none(), "there is no trial any more");
}

#[test]
fn a_trial_goes_when_whoever_began_it_is_gone() {
    let mut b = ab();
    let news = b.try_out(profile("ac", r#"A = "C""#), 7);
    b.give(Order::Gone(8));
    assert_eq!(b.status().profile.as_deref(), Some("ac"));
    b.give(Order::Gone(7));
    assert_eq!(b.status().profile.as_deref(), Some("ab"));
    assert_eq!(
        news.iter().nth(1),
        Some(TrialNews::Ended(Ended::ClientGone))
    );
}

#[test]
fn the_second_of_two_trials_goes_back_to_the_kept_profile() {
    let mut b = ab();
    let first = b.try_out(profile("ac", r#"A = "C""#), 1);
    b.pass(TRIAL / 2);
    b.try_out(profile("ad", r#"A = "D""#), 2);
    assert_eq!(first.iter().nth(1), Some(TrialNews::Ended(Ended::Replaced)));
    b.give(Order::Gone(1));
    assert_eq!(b.status().profile.as_deref(), Some("ad"));
    b.pass(TRIAL);
    assert_eq!(b.status().profile.as_deref(), Some("ab"));
}

#[test]
fn a_trial_during_a_pause_goes_back_to_the_pause() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.give(Order::Pause);
    assert!(!b.computer.is_taken(k));
    b.try_out(profile("ac", r#"A = "C""#), 1);
    assert!(b.computer.is_taken(k));
    b.pass(TRIAL);
    assert_eq!(b.status().mode, Mode::Paused);
    assert!(!b.computer.is_taken(k));
}

#[test]
fn plain_keys_end_with_the_program_that_asked() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.key(k, "A", true);
    b.give(Order::PlainKeys(7, true));
    assert_eq!(b.typed(), "+B -B", "nothing stays down");
    assert!(!b.computer.is_taken(k));
    assert_eq!(b.status().mode, Mode::Paused);
    b.key(k, "A", false);
    b.give(Order::PlainKeys(8, true));
    b.give(Order::Gone(7));
    assert!(!b.computer.is_taken(k), "the other one still wants them");
    b.give(Order::Gone(8));
    assert!(b.computer.is_taken(k));
    assert_eq!(b.status().mode, Mode::Remapping);
}

#[test]
fn the_end_of_plain_keys_does_not_end_a_pause_of_the_user() {
    for end in [Order::PlainKeys(7, false), Order::Gone(7)] {
        let mut b = ab();
        let k = b.plug("kbd");
        b.give(Order::PlainKeys(7, true));
        b.give(Order::Pause);
        b.give(end);
        assert_eq!(b.status().mode, Mode::Paused);
        assert!(!b.computer.is_taken(k));
        b.give(Order::Resume);
        assert!(b.computer.is_taken(k));
    }
}

#[test]
fn a_trial_or_the_user_ends_plain_keys() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.give(Order::PlainKeys(7, true));
    b.give(Order::Resume);
    assert!(b.computer.is_taken(k));
    b.give(Order::PlainKeys(7, true));
    b.try_out(profile("ac", r#"A = "C""#), 1);
    assert!(b.computer.is_taken(k), "a trial nobody can type in is none");
    b.pass(TRIAL);
    assert_eq!(b.status().mode, Mode::Remapping);
}

#[test]
fn emergency_keys_end_a_trial() {
    let mut b = ab();
    let k = b.plug("kbd");
    b.try_out(profile("hostile", HOSTILE), 1);
    for name in ["Escape", "LCtrl", "RCtrl"] {
        b.key(k, name, true);
    }
    let status = b.status();
    assert_eq!(status.mode, Mode::Emergency);
    assert_eq!(status.profile.as_deref(), Some("ab"));
}

#[test]
fn unplugging_releases_what_the_keyboard_held() {
    let mut b = ab();
    let (k, two) = (b.plug("kbd"), b.plug("two"));
    b.key(k, "A", true);
    b.key(two, "C", true);
    let code = 224;
    let state = State::Down;
    b.computer.other(k, Signal::Unnamed { code, state });
    b.turn();
    let _ = b.computer.typed();
    b.computer.unplug(k);
    b.turn();
    let typed: Vec<_> = b.computer.typed().into_iter().map(|(_, s)| s).collect();
    let state = State::Up;
    let (key, press) = (key("B"), false);
    assert_eq!(
        typed,
        [Signal::Unnamed { code, state }, Signal::Key { key, press }]
    );
    let again = b.plug("kbd");
    b.key(again, "A", true);
    assert_eq!(b.typed(), "+B", "plugged in again, it works again");
}

#[test]
fn pause_and_stop_release_and_give_back() {
    for order in [Order::Pause, Order::Stop] {
        let stop = matches!(order, Order::Stop);
        let mut b = ab();
        let k = b.plug("kbd");
        b.key(k, "A", true);
        if stop {
            b.desk.give(order);
            b.service.run().unwrap();
        } else {
            b.give(order);
        }
        assert_eq!(b.typed(), "+B -B");
        assert!(!b.computer.is_taken(k));
    }
}

#[test]
fn a_refused_keyboard_is_tried_again() {
    let mut b = ab();
    b.computer.refuse(Some("another program holds it"));
    let k = b.plug("kbd");
    let device = b.devices().remove(0);
    assert_eq!(device.state, DeviceState::Failed);
    assert_eq!(device.problem.as_deref(), Some("another program holds it"));
    b.computer.refuse(None);
    b.pass(2_100_000);
    assert!(b.computer.is_taken(k));
}

#[test]
fn after_crashes_no_keyboard_is_touched_until_asked() {
    let ab = Some(profile("ab", r#"A = "B""#));
    let mut b = Bench::with(ab, |s| (s.crashes, s.pass_through) = (3, true));
    let k = b.plug("kbd");
    assert!(!b.computer.is_taken(k));
    let status = b.status();
    assert_eq!(status.mode, Mode::PassThrough);
    assert_eq!(status.crashes_in_a_row, 3);
    b.give(Order::Resume);
    assert!(b.computer.is_taken(k));
}

#[test]
fn keys_without_a_name_and_motion_pass_through() {
    let mut b = ab();
    let k = b.plug("kbd");
    let (code, state) = (224, State::Repeat);
    let said = [
        Signal::Unnamed { code, state },
        Signal::Motion { axis: 8, by: -1 },
    ];
    said.iter().for_each(|&s| b.computer.other(k, s));
    b.turn();
    let typed: Vec<_> = b.computer.typed().into_iter().map(|(_, s)| s).collect();
    assert_eq!(typed, said);
}

#[test]
fn a_recording_is_forgotten_on_pause_lock_pause_key_and_emergency() {
    type Act = fn(&mut Bench, keyrx_host::os::KeyboardId);
    let acts: [(&str, Act); 6] = [
        ("off", |b, _| {
            let (reply, _answer) = channel();
            b.give(Order::Record(false, reply));
        }),
        ("lock", |b, _| b.give(Order::Locked)),
        ("pause", |b, _| b.give(Order::Pause)),
        ("plain keys", |b, _| b.give(Order::PlainKeys(1, true))),
        ("the Pause key", |b, k| b.key(k, "Pause", true)),
        ("emergency", |b, k| {
            b.key(k, "Escape", true);
            b.pass(3_000_000);
        }),
    ];
    for (name, act) in acts {
        let mut b = ab();
        let k = b.plug("kbd");
        assert!(!b.status().recording, "off after a start");
        let (reply, on) = channel();
        b.give(Order::Record(true, reply));
        assert!(on.recv().unwrap());
        b.key(k, "A", true);
        b.key(k, "A", false);
        let (reply, taken) = channel();
        b.give(Order::Take(Reveals::AllKeys, reply.clone()));
        let (recording, _) = taken.recv().unwrap().unwrap();
        assert_eq!(recording.events.len(), 2);
        act(&mut b, k);
        assert!(!b.status().recording, "{name}");
        b.give(Order::Take(Reveals::AllKeys, reply));
        assert!(taken.recv().unwrap().is_none(), "{name}");
    }
}
