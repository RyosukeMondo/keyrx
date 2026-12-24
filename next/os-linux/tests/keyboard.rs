//! The service and the kernel: taking, reading and sending.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use evdev::EventType;
use keyrx_host::os::{Keyboard, Os, Taken};
use keyrx_migrate::random::Random;
use keyrx_os_linux::Linux;
use nix::sys::signal::Signal;
use pretend::service::{rules, Service, KEYRX};
use pretend::{pause, reader, wait_until, Eyes, Pretend, Seen, UNNAMED};

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_key_with_a_rule_comes_out_changed_and_only_on_the_output() {
    let mut k = Pretend::new("basic");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::start(&k, &rules("A = \"B\"\nCapsLock = \"Escape\""));
    let mut out = service.output();
    ["A", "C", "CapsLock"].iter().for_each(|n| k.tap(n));
    k.raw(UNNAMED, 1);
    k.raw(UNNAMED, 0);
    out.expect("+B -B +C -C +Escape -Escape +148 -148");
    assert_eq!(plain.typed(), "", "nobody else sees the original keys");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_tap_hold_key_is_decided_in_time_without_another_event() {
    let mut k = Pretend::new("hold");
    let service = Service::start(
        &k,
        &rules(r#"Space = { tap = "Space", hold = "LCtrl", after = 150 }"#),
    );
    let mut out = service.output();
    k.down("Space");
    pause(100);
    assert_eq!(out.typed(), "");
    pause(70);
    assert_eq!(out.typed(), "+LCtrl", "20 ms after it was due at most");
    k.up("Space");
    k.tap("Space");
    out.expect("-LCtrl +Space -Space");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn auto_repeat_does_nothing_for_named_keys_and_passes_for_others() {
    let mut k = Pretend::new("repeat");
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    k.down("A");
    (0..5).for_each(|_| k.raw(30, 2));
    k.up("A");
    k.raw(UNNAMED, 1);
    k.raw(UNNAMED, 2);
    k.raw(UNNAMED, 0);
    out.expect("+B -B +148 =148 -148");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn it_waits_until_no_key_is_down() {
    let mut k = Pretend::new("waits");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::new(KEYRX.as_ref(), &k, &[]);
    k.down("Enter");
    k.down("LShift");
    service.profile("p", &rules("A = \"B\""));
    service.use_and_keep("p");
    let state = || service.ok(&["devices"])["devices"].clone();
    let mine = |devices: &serde_json::Value| {
        let mut all = devices.as_array().unwrap().iter();
        let it = all.find(|d| d["name"] == k.name.as_str()).unwrap();
        it["state"].as_str().unwrap().to_owned()
    };
    assert_eq!(mine(&state()), "waiting_for_keys_up");
    k.up("Enter");
    pause(30);
    assert_eq!(service.held(), 0, "Shift is still down");
    k.up("LShift");
    service.wait_until_held();
    plain.expect("+Enter +LShift -Enter -LShift");
}

/// Somebody types all the time while keyboards are taken and given back: no
/// key may stay down for the others, and none may be lost or doubled.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn taking_in_the_middle_of_typing_loses_nothing() {
    let mut k = Pretend::new("middle");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    let mut typed = 0;
    for round in 0..40 {
        service.ok(&[if round % 2 == 0 { "pause" } else { "resume" }]);
        for tap in 0..30 {
            k.down("F13");
            pause(1);
            k.up("F13");
            // It is taken only in a pause of 2 ms.
            pause(tap % 5);
            typed += 1;
        }
    }
    pause(50);
    let (plain, out) = (plain.look(), out.look());
    let count = |seen: &[Seen], value| seen.iter().filter(|s| s.2 == value).count();
    let presses = count(plain, 1) + count(out, 1);
    assert_eq!(presses, typed, "every press arrived once");
    let turns = |seen: &[Seen]| {
        let mut down = false;
        seen.iter().all(|&(_, _, value)| {
            let fits = down != (value == 1);
            down = value == 1;
            fits
        }) && !down
    };
    assert!(turns(out), "down and up take turns on the output");
    // Giving back with a key down leaves a release without a press at most.
    let last = plain.iter().rev().find(|s| s.2 != 2).unwrap();
    assert_eq!(last.2, 0);
}

/// The same moment as above, hit again and again: a key goes down or up between
/// looking and taking. Whoever else reads the keyboard must not be left with a
/// key that never goes up.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn whoever_else_reads_it_is_never_left_with_a_key_down() {
    let mut k = Pretend::new("race");
    let name = k.name.clone();
    let mut other = reader(&name);
    let mut linux = Linux::open().unwrap();
    let id = |k: &Keyboard| (k.name == name).then_some(k.id);
    let id = linux.keyboards().unwrap().iter().find_map(id).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let typist = std::thread::spawn(move || {
        let mut random = Random(4);
        while !stopped.load(Ordering::Relaxed) {
            (0..random.below(20)).for_each(|_| k.tap("F13"));
            std::thread::sleep(Duration::from_micros(random.below(4_000)));
        }
        k
    });
    let (mut taken, mut left_down) = (0, 0);
    let start = Instant::now();
    while taken < 3_000 && start.elapsed() < Duration::from_secs(20) {
        if linux.take(id).unwrap() == Taken::Yes {
            taken += 1;
            let mut last = 0;
            while let Ok(events) = other.fetch_events() {
                let keys = events.filter(|e| e.event_type() == EventType::KEY);
                last = keys.last().map_or(last, |e| e.value());
            }
            left_down += last;
        }
        linux.let_go(id);
    }
    stop.store(true, Ordering::Relaxed);
    drop(typist.join().unwrap());
    println!("taken {taken} times while somebody typed");
    assert!(taken >= 50, "only {taken}");
    assert_eq!(left_down, 0, "of {taken}");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn events_the_kernel_dropped_leave_no_key_down() {
    let mut k = Pretend::new("dropped");
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    k.down("A");
    out.expect("+B");
    let worker = service.worker();
    service.signal(worker, Signal::SIGSTOP);
    k.up("A");
    // Far more than the kernel keeps for a reader.
    (0..2_000).for_each(|_| k.tap("C"));
    k.down("D");
    service.signal(worker, Signal::SIGCONT);
    wait_until("the release", || {
        out.look().iter().any(|s| s.1 == 48 && s.2 == 0)
    });
    k.up("D");
    pause(50);
    let typed = out.typed();
    // What is down is said first, then what was still queued.
    assert!(
        typed.starts_with("-B +D") && typed.ends_with("-D"),
        "{typed}"
    );
    for name in ["C", "D"] {
        let count = |sign: &str| typed.matches(&format!("{sign}{name}")).count();
        assert_eq!(count("+"), count("-"), "{typed}");
    }
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_keyboard_can_be_pulled_out_and_plugged_in_again() {
    let mut k = Pretend::new("plug");
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    k.down("A");
    out.expect("+B");
    let name = k.name.clone();
    drop(k);
    out.expect("-B");
    wait_until("it to be missed", || service.held() == 0);
    let mut k = Pretend::named(&name);
    service.wait_until_held();
    k.tap("A");
    out.expect("+B -B");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_keyboard_another_program_holds_is_reported_and_tried_again() {
    let k = Pretend::new("busy");
    let other = Eyes::on(&k.name, true);
    let service = Service::new(KEYRX.as_ref(), &k, &[]);
    service.profile("p", &rules("A = \"B\""));
    service.use_and_keep("p");
    let devices = service.ok(&["devices"])["devices"].clone();
    let mut all = devices.as_array().unwrap().iter();
    let it = all.find(|d| d["name"] == k.name.as_str()).unwrap();
    assert_eq!(it["state"], "failed");
    assert_eq!(it["problem"], "another program holds it");
    drop(other);
    service.wait_until_held();
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn outputs_and_things_that_are_no_keyboard_are_not_listed() {
    let k = Pretend::new("list");
    let remote = Pretend::remote(&pretend::unique("remote"));
    let output = Pretend::named("keyrx-out-of-somebody-else");
    let service = Service::start(&k, &rules("A = \"B\""));
    let text = service.ok(&["devices"]).to_string();
    assert!(text.contains(&k.name));
    assert!(!text.contains(&remote.name));
    assert!(!text.contains(&output.name) && !text.contains("keyrx-out"));
}
