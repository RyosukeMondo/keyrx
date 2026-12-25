//! Events that the kernel does not deliver leave no key down.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
#![allow(clippy::expect_used)]

mod pretend;

use nix::sys::signal::Signal;
use pretend::service::{rules, Service};
use pretend::{node, pause, wait_until, Pretend};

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
