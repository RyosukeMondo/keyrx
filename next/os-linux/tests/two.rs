//! Two services on one computer.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::time::Instant;

use nix::sys::signal::Signal;
use pretend::service::{rules, until_plain, Service, KEYRX};
use pretend::{pause, wait_until, Eyes, Pretend};

const CHORD: [&str; 3] = ["LCtrl", "RCtrl", "Escape"];

fn chord(k: &mut Pretend) {
    CHORD.iter().for_each(|n| k.down(n));
    CHORD.iter().for_each(|n| k.up(n));
}

/// The one that has it keeps it, also when another was faster to see it again.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_keyboard_that_was_pulled_out_goes_back_to_the_same_service() {
    let k = Pretend::new("replug");
    let name = k.name.clone();
    let first = Service::start(&k, &rules("A = \"B\""));
    let second = Service::new(KEYRX.as_ref(), &k, &[]);
    second.profile("p", &rules("A = \"C\""));
    second.use_and_keep("p");
    let mut now = Some(k);
    for round in 0..20 {
        drop(now.take());
        wait_until("it to be missed", || first.held() == 0);
        // The first one is slow this time.
        let slow = first.worker();
        first.signal(slow, Signal::SIGSTOP);
        now = Some(Pretend::named(&name));
        pause(150);
        first.signal(slow, Signal::SIGCONT);
        first.wait_until_held();
        assert_eq!((first.held(), second.held()), (1, 0), "round {round}");
    }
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
