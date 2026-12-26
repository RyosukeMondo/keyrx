//! The emergency keys are not forgotten, whatever happens to the process that
//! saw them, or did not see them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
#![allow(clippy::expect_used)]

mod pretend;

use std::process::Stdio;
use std::time::Instant;

use nix::sys::signal::Signal;
use pretend::service::{faulty, rules, until_plain, Service};
use pretend::{pause, wait_until, Eyes, Pretend};

fn chord(k: &mut Pretend) {
    ["LCtrl", "RCtrl", "Escape"].iter().for_each(|n| k.down(n));
    ["Escape", "RCtrl", "LCtrl"].iter().for_each(|n| k.up(n));
}

/// Waits for the worker after `before`, and says what it does.
fn mode_after(service: &Service, before: nix::unistd::Pid) -> String {
    wait_until("the next worker", || service.worker() != before);
    wait_until("it to answer", || service.ask(&["status"]).status.success());
    service.mode()
}

/// As soon as the keyboard is plain the user lets go, and the process can be
/// killed or get no more time from the computer.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn it_is_remembered_if_the_process_ends_in_that_moment() {
    let all = [Signal::SIGKILL, Signal::SIGSTOP].map(|s| [(s, false), (s, true)]);
    for (signal, on_trial) in [all, all].concat().concat() {
        let mut k = Pretend::new("moment");
        let mut plain = Eyes::on(&k.name, false);
        let service = Service::start(&k, &rules("F13 = \"F20\""));
        let mut client = on_trial.then(|| {
            service.profile("new", &rules("F13 = \"F21\""));
            let mut client = service.command(&["profiles", "use", "new"]);
            let client = client.stdout(Stdio::null()).spawn().unwrap();
            wait_until("the trial", || {
                !service.ok(&["status"])["trial_seconds_left"].is_null()
            });
            client
        });
        let worker = service.worker();
        chord(&mut k);
        until_plain(&mut k, &mut plain, Instant::now());
        service.signal(worker, signal);
        let mode = mode_after(&service, worker);
        assert_eq!(mode, "emergency", "{signal:?}, on trial: {on_trial}");
        if let Some(client) = &mut client {
            client.wait().unwrap();
        }
    }
}

/// F24 makes the loop hang for ever, and keys are pressed after that.
fn in_a_hang(press: impl Fn(&mut Pretend)) -> (String, String) {
    let mut k = Pretend::new("hang");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::with(&faulty(), &k, &rules("F13 = \"F24\""), &[]);
    let worker = service.worker();
    // The first key after the start: a mark of a loss can be hidden before it.
    let start = Instant::now();
    k.tap("F13");
    pause(300);
    press(&mut k);
    wait_until("the plain keyboard", || {
        // Not so many that the kernel cannot keep them.
        k.tap("F14");
        pause(200);
        !plain.look().is_empty()
    });
    println!("plain {:?} after it hung", start.elapsed());
    let mode = mode_after(&service, worker);
    assert!(service.said().contains("hangs"));
    (mode, service.ok(&["status"])["notes"].to_string())
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn it_counts_although_nobody_reads_the_keys() {
    let (mode, notes) = in_a_hang(|k| {
        k.tap("A");
        chord(k);
        k.tap("A");
    });
    assert_eq!(mode, "emergency");
    assert!(notes.contains("the emergency keys were pressed"), "{notes}");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_hang_alone_is_no_emergency() {
    let (mode, notes) = in_a_hang(|k| {
        k.down("LCtrl");
        k.tap("Escape");
        k.up("LCtrl");
        chord_without_escape(k);
    });
    assert_eq!(mode, "remapping");
    // It was started again, which it says; nothing about emergency keys.
    assert!(notes.contains("had to start again 1 time"), "{notes}");
    assert!(!notes.contains("emergency"), "{notes}");
}

/// Somebody pressed a lot, and nobody can know what: the plain keyboard stays.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn if_the_kernel_could_not_keep_all_keys_it_is_one() {
    // One key that repeats is enough. It is faster here than on a desk: with its
    // wheel this keyboard has room for 128 events, others have 64.
    let repeats = |k: &mut Pretend| {
        let code = keyrx_os_linux::code_of(pretend::key("F15")).unwrap();
        k.down("F15");
        for _ in 0..100 {
            k.raw(code, 2);
            pause(10);
        }
        k.up("F15");
    };
    let taps = |k: &mut Pretend| (0..100).for_each(|_| k.tap("F15"));
    for press in [&repeats as &dyn Fn(&mut Pretend), &taps] {
        let (mode, notes) = in_a_hang(press);
        assert_eq!(mode, "emergency");
        assert!(notes.contains("more was pressed meanwhile"), "{notes}");
    }
}

/// Two keyboards, or the two halves of one that is split.
fn on_two(rules: &str, press: impl Fn(&Service, &mut Pretend, &mut Pretend)) -> String {
    let (mut one, mut two) = (Pretend::new("one"), Pretend::new("two"));
    let service = Service::new(&faulty(), &one, &["--device", &two.name]);
    service.profile("p", rules);
    service.use_and_keep("p");
    wait_until("both keyboards", || service.held() == 2);
    let worker = service.worker();
    press(&service, &mut one, &mut two);
    mode_after(&service, worker)
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn the_emergency_keys_count_across_two_keyboards_in_a_hang() {
    let mode = on_two(&rules("F13 = \"F24\""), |_, one, two| {
        one.tap("F13");
        pause(300);
        one.down("LCtrl");
        ["RCtrl", "Escape"].iter().for_each(|n| two.down(n));
        ["Escape", "RCtrl"].iter().for_each(|n| two.up(n));
        one.up("LCtrl");
    });
    assert_eq!(mode, "emergency");
}

/// What is typed on a plain keyboard is no business of the last look.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_keyboard_that_was_given_back_is_not_looked_at() {
    let mode = on_two(&rules("F13 = \"F24\""), |service, one, two| {
        let only = format!(
            "version = 1\n[[keyboard]]\nmatch = \"{}\"\n[keyboard.keys]\nF13 = \"F24\"\n",
            one.name
        );
        service.profile("one", &only);
        service.use_and_keep("one");
        wait_until("one keyboard", || service.held() == 1);
        one.tap("F13");
        pause(300);
        (0..100).for_each(|_| two.tap("F15"));
        chord(two);
    });
    assert_eq!(mode, "remapping");
}

fn chord_without_escape(k: &mut Pretend) {
    ["LCtrl", "RCtrl"].iter().for_each(|n| k.down(n));
    ["RCtrl", "LCtrl"].iter().for_each(|n| k.up(n));
}
