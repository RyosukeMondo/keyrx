//! Ways to take the keyboard away for good, or to listen, that an outside
//! review found (2026-12-25).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{chown, MetadataExt, OpenOptionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use pretend::service::{rules, until_plain, Service, KEYRX};
use pretend::{node, pause, wait_until, Eyes, Pretend};

const CHORD: [&str; 3] = ["LCtrl", "RCtrl", "Escape"];

fn chord(k: &mut Pretend) {
    CHORD.iter().for_each(|n| k.down(n));
    CHORD.iter().for_each(|n| k.up(n));
}

/// A line of `/proc/PID/FILE` without its name.
fn line(pid: Pid, file: &str, name: &str) -> String {
    let text = std::fs::read_to_string(format!("/proc/{pid}/{file}")).unwrap();
    let line = text.lines().find_map(|l| l.strip_prefix(name));
    line.unwrap().trim().to_owned()
}

/// Ctrl+Z, and a job in the background that uses the terminal.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_terminal_cannot_stop_it_while_it_holds_the_keyboard() {
    let mut k = Pretend::new("ctrlz");
    let mut plain = Eyes::on(&k.name, false);
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    let (watchdog, worker) = (service.watchdog_pid(), service.worker());
    for signal in [Signal::SIGTSTP, Signal::SIGTTIN, Signal::SIGTTOU] {
        killpg(watchdog, signal).unwrap();
        nix::sys::signal::kill(worker, signal).unwrap();
    }
    pause(200);
    for pid in [watchdog, worker] {
        let state = line(pid, "status", "State:");
        assert!(!state.starts_with('T'), "{state}");
    }
    k.tap("A");
    out.expect("+B -B");
    let start = Instant::now();
    chord(&mut k);
    until_plain(&mut k, &mut plain, start);
    // The session is the sixth word, after the name in brackets.
    let stat = std::fs::read_to_string(format!("/proc/{worker}/stat")).unwrap();
    let session = stat.rsplit(") ").next().unwrap().split(' ').nth(3);
    assert_eq!(session, Some(worker.to_string().as_str()));
}

/// Ctrl+C, Ctrl+\, and a terminal that is closed.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn whatever_else_a_terminal_says_ends_it_well() {
    for signal in [Signal::SIGINT, Signal::SIGQUIT, Signal::SIGHUP] {
        let mut k = Pretend::new("ends");
        let mut plain = Eyes::on(&k.name, false);
        let mut service = Service::start(&k, &rules("A = \"B\""));
        let mut out = service.output();
        k.down("A");
        out.expect("+B");
        killpg(service.watchdog_pid(), signal).unwrap();
        wait_until("the end", || service.watchdog.try_wait().unwrap().is_some());
        assert!(service.watchdog.wait().unwrap().success(), "{signal}");
        out.expect("-B");
        k.up("A");
        until_plain(&mut k, &mut plain, Instant::now());
    }
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_stopped_watchdog_is_noticed_by_the_worker() {
    let mut k = Pretend::new("nodog");
    let mut plain = Eyes::on(&k.name, false);
    let options = ["--freeze-ms", "400"];
    let service = Service::with(KEYRX.as_ref(), &k, &rules("A = \"B\""), &options);
    let mut out = service.output();
    let start = service.signal(service.watchdog_pid(), Signal::SIGSTOP);
    k.tap("A");
    out.expect("+B -B");
    let time = until_plain(&mut k, &mut plain, start);
    println!("SIGSTOP of the watchdog to plain keyboard: {time:?} (limit 0.4 s)");
    assert!(time < Duration::from_millis(3_000));
    service.signal(service.watchdog_pid(), Signal::SIGCONT);
    service.wait_until_held();
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn if_crashes_cannot_be_counted_no_keyboard_is_touched() {
    let mut k = Pretend::new("uncounted");
    let mut plain = Eyes::on(&k.name, false);
    let mut service = Service::start(&k, &rules("A = \"B\""));
    service.stop();
    let count = service.folder.path().join("state/crashes");
    std::fs::remove_file(&count).unwrap();
    std::fs::create_dir(&count).unwrap();
    service.again(&k, &[]);
    let status = service.ok(&["status"]);
    assert_eq!(status["mode"], "pass_through");
    let note = status["notes"][0].as_str().unwrap();
    assert!(note.contains("cannot be counted"), "{note}");
    k.tap("A");
    plain.expect("+A -A");
    service.ok(&["resume"]);
    service.wait_until_held();
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn many_connections_do_not_crash_it() {
    let mut k = Pretend::new("many");
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    let worker = service.worker();
    let connect = || UnixStream::connect(service.folder.path().join("run/control.sock")).unwrap();
    let start = Instant::now();
    let many: Vec<_> = (0..40).map(|_| connect()).collect();
    pause(200);
    let threads: u32 = line(worker, "status", "Threads:").parse().unwrap();
    println!("{threads} threads with 40 connections; the unit allows 64 tasks");
    assert!(threads < 32);
    let mut last = BufReader::new(many.last().unwrap());
    let mut answer = String::new();
    last.read_line(&mut answer).unwrap();
    assert!(answer.contains("too many programs"), "{answer}");
    k.tap("A");
    out.expect("+B -B");
    // They say nothing, so they do not keep others out for long.
    pause(9_000);
    wait_until("room again", || service.held() == 1);
    println!("room again after {:?}", start.elapsed());
    assert_eq!(service.worker(), worker, "it never crashed");
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_crash_does_not_end_the_emergency_or_a_pause() {
    let mut k = Pretend::new("survives");
    let mut plain = Eyes::on(&k.name, false);
    // A key makes the run a good one: three crashes in a row are not the point.
    let options = ["--good-ms", "1"];
    let mut service = Service::with(KEYRX.as_ref(), &k, &rules("A = \"B\""), &options);
    let crash = |service: &Service| {
        let before = service.worker();
        service.signal(before, Signal::SIGKILL);
        wait_until("the next worker", || service.worker() != before);
        wait_until("it to answer", || service.ask(&["status"]).status.success());
    };
    chord(&mut k);
    wait_until("the emergency", || service.mode() == "emergency");
    pause(50);
    crash(&service);
    assert_eq!(service.mode(), "emergency");
    plain.typed();
    k.tap("A");
    plain.expect("+A -A");
    service.ok(&["resume"]);
    service.wait_until_held();
    k.tap("A");
    // Until the next sign of life after it.
    pause(700);
    service.ok(&["pause"]);
    pause(50);
    crash(&service);
    assert_eq!(service.mode(), "paused");
    // Nor does the end of both.
    service.signal(service.watchdog_pid(), Signal::SIGKILL);
    service.watchdog.wait().unwrap();
    service.again(&k, &options);
    assert_eq!(service.mode(), "paused");
    service.ok(&["resume"]);
    service.wait_until_held();
    k.tap("A");
    // Until the next sign of life after it.
    pause(700);
    crash(&service);
    service.wait_until_held();
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_program_cannot_begin_to_record_by_itself() {
    let mut k = Pretend::new("consent");
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    let mut stream = UnixStream::connect(service.folder.path().join("run/control.sock")).unwrap();
    stream
        .write_all(b"{\"v\":1,\"id\":1,\"ask\":\"record\",\"on\":true}\n")
        .unwrap();
    let mut answers = BufReader::new(stream);
    let mut answer = String::new();
    answers.read_line(&mut answer).unwrap();
    assert!(answer.contains("confirm_on_keyboard"), "{answer}");
    // The user goes on typing, with Enter and Space among it.
    for name in ["A", "Enter", "Space"] {
        k.tap(name);
    }
    out.expect("+B -B +Enter -Enter +Space -Space");
    assert_eq!(service.ok(&["status"])["recording"], false);
    assert!(!service.ask(&["why", "--all-keys"]).status.success());
    // On another keyboard, which is not held, it does not count.
    let mut other = Pretend::new("other");
    ["Enter", "Space"].iter().for_each(|n| other.down(n));
    pause(1_300);
    ["Enter", "Space"].iter().for_each(|n| other.up(n));
    assert_eq!(service.ok(&["status"])["recording"], false);
    // On the right one it does, and is not typed.
    ["Enter", "Space"].iter().for_each(|n| k.down(n));
    answer.clear();
    answers.read_line(&mut answer).unwrap();
    assert!(answer.contains("record_began"), "{answer}");
    ["Enter", "Space"].iter().for_each(|n| k.up(n));
    pause(100);
    assert_eq!(out.typed(), "");
}

/// Run as an ordinary user: another program of the same user gets nothing out
/// of the two processes.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn no_other_program_looks_into_either_process() {
    const USER: u32 = 4_000;
    let k = Pretend::new("memory");
    let place = std::fs::metadata(node(&k.name).unwrap()).unwrap();
    // This file belongs to the container only, unlike /dev/input.
    chown("/dev/uinput", Some(USER), None).unwrap();
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("profiles")).unwrap();
    std::fs::write(folder.path().join("profiles/p.toml"), rules("A = \"B\"")).unwrap();
    for path in [folder.path(), &folder.path().join("profiles")] {
        chown(path, Some(USER), None).unwrap();
    }
    let as_user = |program: &str, words: &[&str]| {
        let mut command = Command::new(program);
        command.args(words).stdin(Stdio::null()).uid(USER);
        command.gid(place.gid());
        for name in ["socket", "profiles", "state"] {
            let path = folder.path().join(name);
            command.env(format!("KEYRX_{}", name.to_uppercase()), path);
        }
        command
    };
    let mut watchdog = as_user(KEYRX, &["run", "--device", &k.name]);
    let mut watchdog = watchdog.spawn().unwrap();
    let answers = || {
        let status = as_user(KEYRX, &["status"]).stderr(Stdio::null()).output();
        status.unwrap().status.success()
    };
    wait_until("the service", answers);
    let dog = Pid::from_raw(watchdog.id().cast_signed());
    let children = std::fs::read_to_string(format!("/proc/{dog}/task/{dog}/children"));
    let worker = Pid::from_raw(children.unwrap().trim().parse().unwrap());

    let mut other = as_user("sleep", &["100"]).spawn().unwrap();
    let reads = |pid: Pid, file: &str| {
        let mut read = as_user("cat", &[&format!("/proc/{pid}/{file}")]);
        let read = read.stdout(Stdio::null()).stderr(Stdio::null()).status();
        read.unwrap().success()
    };
    let other_pid = Pid::from_raw(other.id().cast_signed());
    assert!(reads(other_pid, "environ"), "it is possible in general");
    for pid in [dog, worker] {
        assert!(!reads(pid, "environ") && !reads(pid, "maps"), "{pid}");
        let core = line(pid, "limits", "Max core file size");
        assert!(core.starts_with("0 "), "{core}");
        let locked = line(pid, "status", "VmLck:");
        let real = line(pid, "status", "VmRSS:");
        println!("locked in memory: {locked}, really there: {real}");
        assert!(!locked.starts_with("0 "), "it can be written to swap");
    }
    other.kill().unwrap();
    other.wait().unwrap();
    watchdog.kill().unwrap();
    watchdog.wait().unwrap();
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_second_service_never_takes_the_same_keyboard() {
    let mut k = Pretend::new("two");
    let mut plain = Eyes::on(&k.name, false);
    let mut first = Service::start(&k, &rules("A = \"B\""));
    // With the same folder it does not even start.
    let mut same = first.command(&["run", "--device", &k.name]);
    let same = same.output().unwrap();
    assert_eq!(same.status.code(), Some(2));
    let said = String::from_utf8(same.stderr).unwrap();
    assert!(said.contains("another service runs"), "{said}");

    // With another folder it leaves the keyboard alone, also when the
    // emergency keys give it back.
    let second = Service::new(KEYRX.as_ref(), &k, &[]);
    second.profile("p", &rules("A = \"C\""));
    second.use_and_keep("p");
    let device = |s: &Service| {
        let all = s.ok(&["devices"]);
        let mut all = all["devices"].as_array().unwrap().clone().into_iter();
        all.find(|d| d["name"] == k.name.as_str()).unwrap()
    };
    let failed = device(&second);
    assert_eq!(failed["state"], "failed");
    assert!(failed["problem"]
        .as_str()
        .unwrap()
        .contains("another keyrx"));
    chord(&mut k);
    let time = until_plain(&mut k, &mut plain, Instant::now());
    println!("plain after {time:?}, with a second service");
    pause(2_500);
    plain.typed();
    k.tap("A");
    plain.expect("+A -A");
    assert_eq!(second.held(), 0);
    first.stop();
    second.ok(&["resume"]);
    second.wait_until_held();
}

/// Everything of a service that hangs is noticed; here its messages: nobody
/// reads them, as in a terminal stopped by Ctrl+S.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn nobody_has_to_read_its_messages() {
    let mut k = Pretend::new("mute");
    let mut plain = Eyes::on(&k.name, false);
    let folder = tempfile::tempdir().unwrap();
    let (read, write) = std::io::pipe().unwrap();
    // Another way to the same pipe, which says when it is full.
    let mut full = std::fs::File::options()
        .write(true)
        .custom_flags(nix::fcntl::OFlag::O_NONBLOCK.bits())
        .open(format!("/proc/self/fd/{}", write.as_raw_fd()))
        .unwrap();
    while full.write(b".").is_ok() {}
    let mut command = Command::new(KEYRX);
    let at = |name: &str| folder.path().join(name);
    std::fs::create_dir(at("profiles")).unwrap();
    std::fs::write(at("profiles/p.toml"), rules("A = \"B\"")).unwrap();
    let environment = |command: &mut Command| {
        for name in ["socket", "profiles", "state"] {
            command.env(format!("KEYRX_{}", name.to_uppercase()), at(name));
        }
    };
    environment(&mut command);
    let command = command.args(["run", "--device", &k.name]).stderr(write);
    let mut watchdog = command.spawn().unwrap();
    let status = || {
        let mut ask = Command::new(KEYRX);
        environment(&mut ask);
        let output = ask.args(["status", "--json"]).output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    };
    wait_until("the service", || status().contains("no_profile"));
    let pid = std::fs::read_to_string(format!("/proc/{0}/task/{0}/children", watchdog.id()));
    let worker = Pid::from_raw(pid.unwrap().trim().parse().unwrap());
    nix::sys::signal::kill(worker, Signal::SIGKILL).unwrap();
    pause(300);
    wait_until("the next worker", || status().contains("no_profile"));
    k.tap("A");
    plain.expect("+A -A");
    watchdog.kill().unwrap();
    watchdog.wait().unwrap();
    drop(read);
}
