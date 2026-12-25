//! The service and the kernel: taking, reading and sending.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use keyrx_host::os::{Event, Keyboard, Os, Signal as Said, Taken};
use keyrx_migrate::random::Random;
use keyrx_os_linux::{code_of, Linux, OUTPUT_PREFIX};
use nix::sys::signal::Signal;
use pretend::service::{rules, Service, KEYRX};
use pretend::{key, node, pause, wait_until, Eyes, Pretend, Seen, UNNAMED};

/// An output has the name of its process, so two tests with one of their own
/// cannot run at once.
fn one_output() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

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

/// Typed one after the other, so that it can be told which one is missing.
const ROW: [&str; 12] = [
    "F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
];

/// Where the presses that somebody saw do not follow each other.
fn out_of_row(plain: &[Seen], out: &[Seen]) -> Vec<String> {
    let presses = |seen: &[Seen], who| {
        let presses = seen.iter().filter(|s| s.2 == 1);
        let row = |s: &Seen| ROW.iter().position(|n| code_of(key(n)) == Some(s.1));
        let all: Vec<_> = presses.map(|s| (s.0, row(s).unwrap(), who)).collect();
        all
    };
    let mut all = presses(plain, "direct");
    all.extend(presses(out, "sent"));
    all.sort();
    let wrong = all
        .windows(2)
        .filter(|w| w[1].1 != (w[0].1 + 1) % ROW.len());
    let words = wrong.map(|w| {
        let time = w[1].0.duration_since(w[0].0).unwrap();
        let (before, after) = (ROW[w[0].1], ROW[w[1].1]);
        format!("{before} {} then {after} {} after {time:?}", w[0].2, w[1].2)
    });
    words.collect()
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
            let key = ROW[typed % ROW.len()];
            k.down(key);
            pause(1);
            k.up(key);
            // It is taken only in a pause of 2 ms.
            pause(tap % 5);
            typed += 1;
        }
    }
    // The last keys may still be on their way. If too few come, it is said below.
    let ups = |eyes: &mut Eyes| eyes.look().iter().filter(|s| s.2 == 0).count();
    let start = Instant::now();
    while ups(&mut plain) + ups(&mut out) < typed && start.elapsed() < Duration::from_secs(5) {
        pause(10);
    }
    pause(50);
    let (plain, out) = (plain.look(), out.look());
    let wrong = out_of_row(plain, out);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let presses = |seen: &[Seen]| seen.iter().filter(|s| s.2 == 1).count();
    assert_eq!(presses(plain) + presses(out), typed);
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

/// The same moments as above, hit thousands of times: a key goes down or up
/// just before or after a keyboard is taken or given back. Whoever else reads
/// it must not be left with a key that never goes up, and every press goes to
/// exactly one of the two.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn no_key_is_lost_or_left_down_while_a_keyboard_changes_hands() {
    let mut k = Pretend::new("race");
    let name = k.name.clone();
    let mut others = Eyes::on(&name, false);
    let _alone = one_output();
    let mut linux = Linux::open().unwrap();
    // The only one of this process: `Service` runs in processes of its own.
    let mut out = Eyes::on(&format!("{OUTPUT_PREFIX}{}", std::process::id()), true);
    let id = |k: &Keyboard| (k.name == name).then_some(k.id);
    let id = linux.keyboards().unwrap().iter().find_map(id).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let typist = std::thread::spawn(move || {
        let (mut random, mut typed) = (Random(4), 0);
        while !stopped.load(Ordering::Relaxed) {
            for _ in 0..random.below(6) {
                k.tap("F13");
                typed += 1;
            }
            std::thread::sleep(Duration::from_micros(random.below(8_000)));
        }
        (k, typed)
    });
    let press = |signal: Said| matches!(signal, Said::Key { press: true, .. });
    let (mut taken, mut mine) = (0, 0);
    let start = Instant::now();
    while taken < 1_000 && start.elapsed() < Duration::from_secs(20) {
        if linux.take(id).unwrap() == Taken::Yes {
            taken += 1;
            wait_until("the others to see all keys up", || {
                others.look().last().is_none_or(|seen| seen.2 == 0)
            });
            let mut events = Vec::new();
            linux.wait(Some(linux.now() + 500), &mut events).unwrap();
            let ours = |e: &&Event| matches!(e, Event::Input { signal, .. } if press(*signal));
            mine += events.iter().filter(ours).count();
        } else if taken % 2 == 0 {
            // As the service does: tried again with the same open files.
            continue;
        }
        let last = linux.let_go(id);
        mine += last.iter().filter(|(_, s)| press(*s)).count();
    }
    stop.store(true, Ordering::Relaxed);
    let (_k, typed) = typist.join().unwrap();
    pause(100);
    let presses = |eyes: &mut Eyes| eyes.look().iter().filter(|s| s.2 == 1).count();
    let (direct, out) = (presses(&mut others), presses(&mut out));
    println!("taken {taken} times; of {typed} presses {direct} direct, {mine} read, {out} typed");
    assert!(taken >= 50, "only {taken}");
    assert_eq!(direct + mine + out, typed);
}

/// The two short moments that chance hits too rarely: while the files are opened,
/// and between the last look and the grab.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_key_typed_while_a_keyboard_is_opened_or_taken_is_not_lost() {
    let mut k = Pretend::new("moment");
    let name = k.name.clone();
    let mut others = Eyes::on(&name, false);
    let _alone = one_output();
    let mut linux = Linux::open().unwrap();
    let mut out = Eyes::on(&format!("{OUTPUT_PREFIX}{}", std::process::id()), true);
    let id = |k: &Keyboard| (k.name == name).then_some(k.id);
    let id = linux.keyboards().unwrap().iter().find_map(id).unwrap();
    let (tell, told) = channel::<(Instant, u64)>();
    let (done, typed) = channel();
    let typist = std::thread::spawn(move || {
        for (when, hold) in told {
            while Instant::now() < when {
                std::hint::spin_loop();
            }
            k.down("F13");
            if hold > 0 {
                std::thread::sleep(Duration::from_micros(hold));
            }
            k.up("F13");
            done.send(()).unwrap();
        }
    });
    let press = |signal: &Said| matches!(signal, Said::Key { press: true, .. });
    let (mut random, mut taken, mut read) = (Random(5), 0, 0);
    let rounds = 400;
    for round in 0..rounds {
        let opened = (random.below(120), 0);
        let grabbed = (2_050 + random.below(120), 300);
        let (after, hold) = [opened, grabbed][round % 2];
        let start = Instant::now() + Duration::from_micros(200);
        let when = start + Duration::from_micros(after);
        tell.send((when, hold)).unwrap();
        while Instant::now() < start {
            std::hint::spin_loop();
        }
        let is_taken = linux.take(id).unwrap() == Taken::Yes;
        taken += usize::from(is_taken);
        typed.recv().unwrap();
        // The first key after a grab is the one a hidden mark would cost.
        tell.send((Instant::now(), 0)).unwrap();
        typed.recv().unwrap();
        if is_taken {
            let mut events = Vec::new();
            linux.wait(Some(linux.now() + 500), &mut events).unwrap();
            let ours = |e: &&Event| matches!(e, Event::Input { signal, .. } if press(signal));
            read += events.iter().filter(ours).count();
        }
        let last = linux.let_go(id);
        read += last.iter().filter(|(_, s)| press(s)).count();
        let is_up = |eyes: &mut Eyes| eyes.look().last().is_none_or(|seen| seen.2 == 0);
        wait_until("no key to be down for the others", || is_up(&mut others));
    }
    drop(tell);
    typist.join().unwrap();
    pause(50);
    let presses = |eyes: &mut Eyes| eyes.look().iter().filter(|s| s.2 == 1).count();
    let (direct, out) = (presses(&mut others), presses(&mut out));
    println!("taken {taken} of {rounds}: {direct} direct, {read} read, {out} typed");
    assert_eq!(direct + read + out, 2 * rounds);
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

/// Takes the release out of the queue of the service while it is stopped, as a
/// flood of events was seen to do: the kernel leaves no mark. Asking which keys
/// are down does that to the open file that asks, and this is the very file of
/// the service.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_release_that_is_lost_without_a_mark_is_found() {
    use rustix::process::{pidfd_getfd, pidfd_open, Pid, PidfdFlags, PidfdGetfdFlags};
    let mut k = Pretend::new("no mark");
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    k.down("A");
    out.expect("+B");
    let worker = service.worker();
    service.signal(worker, Signal::SIGSTOP);
    k.up("A");
    pause(20);
    let node = node(&k.name).unwrap();
    let process = Pid::from_raw(worker.as_raw()).unwrap();
    let process = pidfd_open(process, PidfdFlags::empty()).unwrap();
    let mut files = 0;
    for entry in std::fs::read_dir(format!("/proc/{worker}/fd")).unwrap() {
        let entry = entry.unwrap();
        if std::fs::read_link(entry.path()).is_ok_and(|to| to == node) {
            let number = entry.file_name().to_str().unwrap().parse().unwrap();
            let same = pidfd_getfd(&process, number, PidfdGetfdFlags::empty()).unwrap();
            ask_for_keys(&same);
            files += 1;
        }
    }
    assert!(files >= 2, "the one that reads and its witness");
    service.signal(worker, Signal::SIGCONT);
    out.expect("-B");
}

#[allow(unsafe_code)]
fn ask_for_keys(file: &std::os::fd::OwnedFd) {
    use std::os::fd::AsRawFd;
    nix::ioctl_read_buf!(keys_down, b'E', 0x18, u8);
    let mut bits = [0; 96];
    // SAFETY: the kernel writes into `bits` only, whose length it is told.
    unsafe { keys_down(file.as_raw_fd(), &mut bits) }.unwrap();
    assert_eq!(bits, [0; 96], "the key is up");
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
