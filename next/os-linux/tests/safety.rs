//! The six layers of `docs/rebuild/13-design-os.md`, each seen from outside:
//! only by what is typed on a pretend keyboard and what arrives.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::process::{Child, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use nix::sys::signal::Signal;
use nix::unistd::Pid;
use pretend::service::{faulty, rules, until_plain, Service, KEYRX};
use pretend::{pause, wait_until, word, Eyes, Pretend};

const HOSTILE: &str = "Escape = \"A\"\nLCtrl = \"B\"\nRCtrl = \"C\"\nF13 = \"D\"";

/// How it ended. It fails instead of waiting for ever.
fn ended(child: &mut Child) -> ExitStatus {
    wait_until("a command to end", || child.try_wait().unwrap().is_some());
    child.wait().unwrap()
}

fn is_there(pid: Pid) -> bool {
    let status = std::fs::read_to_string(format!("/proc/{pid}/stat"));
    status.is_ok_and(|s| !s.contains(") Z "))
}

// Layer 1: emergency keys.

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_1_both_ctrl_and_escape() {
    let mut k = Pretend::new("chord");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::start(&k, &rules(HOSTILE));
    let mut out = service.output();
    let start = Instant::now();
    ["LCtrl", "RCtrl", "Escape"].iter().for_each(|n| k.down(n));
    ["Escape", "RCtrl", "LCtrl"].iter().for_each(|n| k.up(n));
    let time = until_plain(&mut k, &mut plain, start);
    println!("emergency keys to plain keyboard: {time:?}");
    wait_until("the emergency", || service.mode() == "emergency");
    // What was typed in the moment of the give-back is plain, too.
    wait_until("the releases", || {
        out.look().last().is_some_and(|seen| word(seen) == "-B")
    });
    let typed = out.typed().replace(" +F13 -F13", "");
    assert_eq!(typed, "+B +C -C -B");
    service.ok(&["resume"]);
    service.wait_until_held();
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_1_escape_alone_for_five_seconds() {
    let mut k = Pretend::new("escape");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::start(&k, &rules(HOSTILE));
    let mut out = service.output();
    k.down("Escape");
    let start = Instant::now();
    pause(4_900);
    assert_eq!(service.held(), 1);
    assert_eq!(out.typed(), "+A");
    wait_until("the release", || !out.look().is_empty());
    let time = start.elapsed();
    println!("Escape held to release: {time:?} (limit 5 s)");
    assert!(time < Duration::from_millis(5_200), "{time:?}");
    out.expect("-A");
    k.up("Escape");
    until_plain(&mut k, &mut plain, Instant::now());
    assert_eq!(service.mode(), "emergency");
}

// Layer 2: a trial.

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_2_a_new_profile_goes_unless_it_is_kept() {
    let mut k = Pretend::new("trial");
    let service = Service::with(
        KEYRX.as_ref(),
        &k,
        &rules("A = \"B\""),
        &["--trial-ms", "700"],
    );
    let mut out = service.output();
    service.profile("new", &rules("A = \"C\""));
    let mut client = service.command(&["profiles", "use", "new"]);
    let mut client = client.stdout(Stdio::null()).spawn().unwrap();
    let on_trial = || !service.ok(&["status"])["trial_seconds_left"].is_null();
    wait_until("the trial", on_trial);
    let start = Instant::now();
    k.tap("A");
    k.down("A");
    out.expect("+C -C +C");
    let gone = ended(&mut client);
    println!("trial of 700 ms took about {:?}", start.elapsed());
    assert!(!gone.success(), "it was not kept");
    out.expect("-C");
    k.up("A");
    k.tap("A");
    out.expect("+B -B");
    service.use_and_keep("new");
    pause(800);
    k.tap("A");
    out.expect("+C -C");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_2_a_new_profile_goes_when_whoever_tried_it_is_killed() {
    let mut k = Pretend::new("client");
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    service.profile("new", &rules("A = \"C\""));
    let mut client = service.command(&["profiles", "use", "new"]);
    let mut client = client.stdout(Stdio::null()).spawn().unwrap();
    let on_trial = || !service.ok(&["status"])["trial_seconds_left"].is_null();
    wait_until("the trial", on_trial);
    client.kill().unwrap();
    ended(&mut client);
    let time = wait_until("the end of the trial", || !on_trial());
    println!("client killed to old profile: {time:?} (it would have been 15 s)");
    k.tap("A");
    out.expect("+B -B");
}

// Layer 3: the watchdog.

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_3_a_stopped_service_is_ended() {
    let mut k = Pretend::new("frozen");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    k.down("A");
    out.expect("+B");
    let start = service.signal(service.worker(), Signal::SIGSTOP);
    let time = until_plain(&mut k, &mut plain, start);
    println!("SIGSTOP to plain keyboard: {time:?} (limit 2 s)");
    assert!(time < Duration::from_millis(2_600));
    out.expect("-B");
    out.wait_until_gone();
    k.up("A");
    service.wait_until_held();
    assert!(service.said().contains("frozen"));
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_3_a_loop_that_hangs_is_noticed_although_the_process_lives() {
    let mut k = Pretend::new("hangs");
    let mut plain = Eyes::on(&k.name, false);
    let profile = rules("A = \"F24\"");
    let options = ["--freeze-ms", "600"];
    let service = Service::with(&faulty(), &k, &profile, &options);
    let start = Instant::now();
    k.tap("A");
    pause(100);
    // The socket is alive; only the loop is not.
    let answer = service.ask(&["profiles", "check", "first"]);
    assert!(answer.status.success());
    let time = until_plain(&mut k, &mut plain, start);
    println!("hanging loop to plain keyboard: {time:?} (limit 0.6 s)");
    assert!(time < Duration::from_millis(1_000));
    wait_until("the reason", || {
        service.said().contains("because it was frozen")
    });
    assert!(!service.said().contains("crashed"), "{}", service.said());
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_3_an_idle_service_is_not_ended() {
    let k = Pretend::new("idle");
    let options = ["--freeze-ms", "300"];
    let service = Service::with(KEYRX.as_ref(), &k, &rules("A = \"B\""), &options);
    let worker = service.worker();
    pause(2_000);
    assert_eq!(service.worker(), worker);
    // A computer that sleeps stops both, whichever wakes up first.
    let watchdog = service.watchdog_pid();
    for pid in [worker, watchdog] {
        service.signal(pid, Signal::SIGSTOP);
    }
    pause(800);
    service.signal(watchdog, Signal::SIGCONT);
    pause(100);
    service.signal(worker, Signal::SIGCONT);
    pause(500);
    assert_eq!(service.worker(), worker);
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_3_without_a_watchdog_the_service_ends() {
    for frozen in [false, true] {
        let mut k = Pretend::new("watchdog");
        let mut plain = Eyes::on(&k.name, false);
        let service = Service::start(&k, &rules("A = \"B\""));
        let worker = service.worker();
        if frozen {
            service.signal(worker, Signal::SIGSTOP);
        }
        let start = service.signal(service.watchdog_pid(), Signal::SIGKILL);
        let time = until_plain(&mut k, &mut plain, start);
        println!("watchdog killed, service frozen: {frozen}: plain after {time:?}");
        assert!(time < Duration::from_millis(500));
        wait_until("the worker to end", || !is_there(worker));
    }
}

// Layer 4: the kernel gives the keyboard back.

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_4_kill_9_gives_the_keyboard_back_and_leaves_nothing_down() {
    let mut k = Pretend::new("kill");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::start(&k, &rules("A = \"LShift\""));
    let mut out = service.output();
    k.down("A");
    out.expect("+LShift");
    let start = service.signal(service.worker(), Signal::SIGKILL);
    let time = until_plain(&mut k, &mut plain, start);
    println!("kill -9 to plain keyboard: {time:?}");
    out.expect("-LShift");
    out.wait_until_gone();
    k.up("A");
    service.wait_until_held();
    println!("kill -9 to remapping again: {:?}", start.elapsed());
    let mut out = service.output();
    k.tap("A");
    out.expect("+LShift -LShift");
}

// Layer 5: crashes in a row.

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_5_after_three_crashes_it_touches_no_keyboard() {
    let mut k = Pretend::new("crashes");
    let mut plain = Eyes::on(&k.name, false);
    let mut service = Service::with(&faulty(), &k, &rules("A = \"F23\""), &[]);
    for crash in 1..=3 {
        let before = service.worker();
        k.tap("A");
        wait_until("the next worker", || service.worker() != before);
        wait_until("it to answer", || service.ask(&["status"]).status.success());
        if crash < 3 {
            service.wait_until_held();
        }
    }
    let status = service.ok(&["status"]);
    assert_eq!(status["mode"], "pass_through");
    assert_eq!(status["crashes_in_a_row"], 3);
    assert!(status["notes"][0].as_str().unwrap().contains("3 times"));
    assert_eq!(service.held(), 0);
    plain.typed();
    k.tap("A");
    plain.expect("+A -A");
    // Starting it again does not forget the crashes, only the user can.
    service.stop();
    service.again(&k, &[]);
    assert_eq!(service.mode(), "pass_through");
    service.ok(&["resume"]);
    service.wait_until_held();
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_5_a_good_run_in_between_forgets_the_crashes() {
    let mut k = Pretend::new("good");
    let options = ["--good-ms", "200"];
    let service = Service::with(KEYRX.as_ref(), &k, &rules("A = \"B\""), &options);
    for _ in 0..5 {
        k.tap("A");
        pause(900);
        service.signal(service.worker(), Signal::SIGKILL);
        pause(100);
        service.wait_until_held();
    }
    assert_eq!(service.ok(&["status"])["crashes_in_a_row"], 1);
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_5_a_profile_on_trial_that_crashes_is_not_used_again() {
    let mut k = Pretend::new("trialcrash");
    let service = Service::with(&faulty(), &k, &rules("A = \"B\""), &[]);
    service.profile("bad", &rules("A = \"F23\""));
    let mut client = service.command(&["profiles", "use", "bad"]);
    let mut client = client.stdout(Stdio::null()).spawn().unwrap();
    let on_trial = || !service.ok(&["status"])["trial_seconds_left"].is_null();
    wait_until("the trial", on_trial);
    k.tap("A");
    assert!(!ended(&mut client).success());
    service.wait_until_held();
    assert_eq!(service.ok(&["status"])["profile"], "first");
    let mut out = service.output();
    k.tap("A");
    out.expect("+B -B");
}

// Layer 6: what is held is released.

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_6_stop_pause_and_change_release_what_is_held() {
    let mut k = Pretend::new("held");
    let mut plain = Eyes::on(&k.name, false);
    let mut service = Service::start(&k, &rules("A = \"LCtrl+C\""));
    service.profile("other", &rules("A = \"X\""));
    let mut out = service.output();
    let held = "+LCtrl +C";
    k.down("A");
    out.expect(held);
    service.use_and_keep("other");
    out.expect("-C -LCtrl");
    k.up("A");
    k.down("A");
    out.expect("+X");
    service.ok(&["pause"]);
    out.expect("-X");
    k.up("A");
    until_plain(&mut k, &mut plain, Instant::now());
    service.ok(&["resume"]);
    service.wait_until_held();
    k.down("A");
    out.expect("+X");
    service.stop();
    out.expect("-X");
    out.wait_until_gone();
}

/// The watchdog waits for 0.3 s only, but not for one that ends.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_6_a_stop_that_takes_long_is_no_crash() {
    let mut k = Pretend::new("slow end");
    let options = ["--freeze-ms", "300"];
    let mut service = Service::with(&faulty(), &k, &rules("A = \"F22\""), &options);
    let mut out = service.output();
    k.tap("A");
    out.expect("+F22 -F22");
    service.stop();
    assert!(!service.said().contains("crashed"), "{}", service.said());
}

/// Killed politely, as systemd does it.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn layer_6_sigterm_ends_it_well() {
    let mut k = Pretend::new("term");
    let mut service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    let worker = service.worker();
    k.down("A");
    out.expect("+B");
    service.signal(service.watchdog_pid(), Signal::SIGTERM);
    wait_until("the end", || service.watchdog.try_wait().unwrap().is_some());
    assert!(service.watchdog.wait().unwrap().success());
    assert!(!is_there(worker));
    out.expect("-B");
}
