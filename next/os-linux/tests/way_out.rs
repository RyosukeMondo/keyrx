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
fn in_a_hang(press: impl Fn(&mut Pretend)) -> String {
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
    mode
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn it_counts_although_nobody_reads_the_keys() {
    let mode = in_a_hang(|k| {
        k.tap("A");
        chord(k);
        k.tap("A");
    });
    assert_eq!(mode, "emergency");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_hang_alone_is_no_emergency() {
    let mode = in_a_hang(|k| {
        k.down("LCtrl");
        k.tap("Escape");
        k.up("LCtrl");
        chord_without_escape(k);
    });
    assert_eq!(mode, "remapping");
}

/// Somebody pressed a lot, and nobody can know what: the plain keyboard stays.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn if_the_kernel_could_not_keep_all_keys_it_is_one() {
    let mode = in_a_hang(|k| {
        chord(k);
        (0..100).for_each(|_| k.tap("F15"));
    });
    assert_eq!(mode, "emergency");
}

fn chord_without_escape(k: &mut Pretend) {
    ["LCtrl", "RCtrl"].iter().for_each(|n| k.down(n));
    ["RCtrl", "LCtrl"].iter().for_each(|n| k.up(n));
}
