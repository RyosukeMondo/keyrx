//! Whether the user is there, asked of a pretend logind on a bus of its own.
#![allow(clippy::unwrap_used, clippy::panic)]
#![cfg(target_os = "linux")]

mod bus;

use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::Duration;

use bus::{bus, Bus, Script};
use keyrx_host::session::Presence::{self, Away, Present, Unknown};
use keyrx_os_linux::watch_session_at;

const ME: u32 = 4321;

fn logind(bus: &Bus) -> Script {
    let logind = Script::start(bus, "logind.py", include_str!("pretend/logind.py"));
    logind.done();
    logind
}

fn watch(address: &str) -> Receiver<Presence> {
    let (said, heard) = channel();
    let tell = Box::new(move |now| said.send(now).is_ok());
    watch_session_at(address.to_owned(), ME, tell);
    heard
}

/// The next news, or nothing within a moment.
fn next(heard: &Receiver<Presence>) -> Option<Presence> {
    heard.recv_timeout(Duration::from_millis(500)).ok()
}

#[test]
fn it_follows_lock_switch_sleep_and_logout() {
    let bus = bus();
    let mut logind = logind(&bus);
    logind.say(&format!("add mine {ME}"));
    logind.say("add other 77");
    let heard = watch(&bus.address);
    assert_eq!(next(&heard), Some(Present));

    for (line, news) in [
        ("set mine LockedHint true", Some(Away)),
        ("set mine LockedHint false", Some(Present)),
        // Another user logs in at the same computer.
        ("set mine Active false", Some(Away)),
        ("set other Active true", None),
        ("set mine Active true", Some(Present)),
        ("set other LockedHint true", None),
        ("set mine Remote true", Some(Away)),
        ("set mine Remote false", Some(Present)),
        // Not in front of the keyboards, although logind calls it active.
        ("seat mine", Some(Away)),
        ("seat mine seat0", Some(Present)),
        ("seat mine seat1", Some(Away)),
        ("seat mine seat0", Some(Present)),
        ("text mine Class greeter", Some(Away)),
        ("text mine Class user", Some(Present)),
    ] {
        logind.say(line);
        assert_eq!(next(&heard), news, "{line}");
    }

    // A lock is told at once, although the hint has not changed yet.
    for line in ["lock mine", "sleep true"] {
        logind.say(line);
        assert_eq!(next(&heard), Some(Away), "{line}");
        assert_eq!(next(&heard), Some(Present), "{line}: asked again");
    }
    logind.say("remove mine");
    assert_eq!(next(&heard), Some(Away));
    logind.say(&format!("add mine {ME}"));
    assert_eq!(next(&heard), Some(Present));
}

#[test]
fn without_an_answer_it_is_unknown_until_there_is_one() {
    let bus = bus();
    let nowhere = watch("unix:path=/nonexistent/bus");
    assert_eq!(next(&nowhere), Some(Unknown));
    let heard = watch(&bus.address);
    assert_eq!(next(&heard), Some(Unknown), "there is a bus but no logind");
    let mut logind = logind(&bus);
    logind.say(&format!("add mine {ME}"));
    let news = heard.recv_timeout(Duration::from_secs(8));
    assert_eq!(news, Ok(Present), "it asks again after 5 s");
    drop(logind);
    assert_eq!(next(&heard), Some(Unknown));
}

/// The memory of this process, in bytes.
fn memory() -> u64 {
    let text = std::fs::read_to_string("/proc/self/statm").unwrap();
    let pages: u64 = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    pages * 4096
}

/// Another program sends signals in the name of logind as fast as it can.
#[test]
fn what_other_programs_send_takes_no_memory_and_is_not_believed() {
    let bus = bus();
    let mut logind = logind(&bus);
    logind.say(&format!("add mine {ME}"));
    let heard = watch(&bus.address);
    assert_eq!(next(&heard), Some(Present));
    let before = memory();
    let mut flood = Script::start(&bus, "flood.py", include_str!("pretend/flood.py"));
    let news = heard.recv_timeout(Duration::from_secs(3));
    assert_eq!(news, Err(RecvTimeoutError::Timeout), "nothing is believed");
    logind.say("set mine LockedHint true");
    let news = heard.recv_timeout(Duration::from_secs(10));
    assert_eq!(news, Ok(Away), "the real one is still heard");
    let grown = memory().saturating_sub(before);
    drop(flood.process.0.stdin.take());
    let sent: u64 = flood.hear().parse().unwrap();
    println!("sent {} MB, memory grew by {} kB", sent >> 20, grown >> 10);
    assert!(sent > 20 << 20, "too little to say anything: {sent}");
    assert!(grown < 8 << 20, "{grown} bytes");
}

/// Nobody has so many sessions. Whoever says so, it takes no memory here.
#[test]
fn an_answer_that_is_too_long_is_not_read() {
    let bus = bus();
    let mut logind = logind(&bus);
    (0..1_200).for_each(|i| logind.say(&format!("add mine{i} {ME}")));
    let news = watch(&bus.address).recv_timeout(Duration::from_secs(20));
    assert_eq!(news, Ok(Unknown));
}

/// Only looks: the logind of this computer gives an answer of the right form.
#[test]
fn a_real_logind_is_understood() {
    if !Path::new("/run/dbus/system_bus_socket").exists() {
        eprintln!("NOT TESTED: no system bus");
        return;
    }
    let (said, heard) = channel();
    let tell = Box::new(move |now| said.send(now).is_ok());
    let uid = nix::unistd::getuid().as_raw();
    watch_session_at("unix:path=/run/dbus/system_bus_socket".into(), uid, tell);
    let now = heard.recv_timeout(Duration::from_secs(8)).unwrap();
    println!("the session of this user is {now:?}");
    if Path::new("/run/systemd/seats").exists() {
        assert_ne!(now, Unknown);
    }
}
