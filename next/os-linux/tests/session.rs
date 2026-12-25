//! Whether the user is there, asked of a pretend logind on a bus of its own.
//! It needs `dbus-daemon` and Python with `dbus` and `gi` (Debian:
//! python3-dbus, python3-gi); without them it says so and passes.
#![allow(clippy::unwrap_used, clippy::panic)]
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use keyrx_host::session::Presence::{self, Away, Present, Unknown};
use keyrx_os_linux::watch_session_at;

const PYTHON: &str = "/usr/bin/python3";
const ME: u32 = 4321;

struct Ends(Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A bus where everybody may be logind.
struct Bus {
    address: String,
    _daemon: Ends,
    folder: tempfile::TempDir,
}

fn bus() -> Option<Bus> {
    let has = Command::new(PYTHON)
        .args(["-c", "import dbus.service, gi.repository.GLib"])
        .stderr(Stdio::null())
        .status();
    let folder = tempfile::tempdir().unwrap();
    let socket = folder.path().join("bus");
    let address = format!("unix:path={}", socket.display());
    let daemon = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--address", &address])
        .stderr(Stdio::null())
        .spawn();
    let (Ok(daemon), true) = (daemon, has.is_ok_and(|s| s.success())) else {
        eprintln!("NOT TESTED: no dbus-daemon, or no Python with dbus and gi");
        return None;
    };
    let daemon = Ends(daemon);
    wait_for(&socket);
    Some(Bus {
        address,
        _daemon: daemon,
        folder,
    })
}

fn wait_for(file: &Path) {
    for _ in 0..200 {
        if file.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("no {}", file.display());
}

struct Logind {
    process: Ends,
    answers: Box<dyn BufRead>,
}

impl Logind {
    fn start(bus: &Bus) -> Self {
        let script = bus.folder.path().join("logind.py");
        std::fs::write(&script, include_str!("pretend/logind.py")).unwrap();
        let mut process = Command::new(PYTHON)
            .arg("-I")
            .arg(script)
            .arg(&bus.address)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let answers = Box::new(BufReader::new(process.stdout.take().unwrap()));
        let process = Ends(process);
        let mut logind = Self { process, answers };
        logind.done();
        logind
    }

    fn done(&mut self) {
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        assert_eq!(line, "done\n");
    }

    fn say(&mut self, line: &str) {
        writeln!(self.process.0.stdin.as_mut().unwrap(), "{line}").unwrap();
        self.done();
    }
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
    let Some(bus) = bus() else { return };
    let mut logind = Logind::start(&bus);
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
    let Some(bus) = bus() else { return };
    let nowhere = watch("unix:path=/nonexistent/bus");
    assert_eq!(next(&nowhere), Some(Unknown));
    let heard = watch(&bus.address);
    assert_eq!(next(&heard), Some(Unknown), "there is a bus but no logind");
    let mut logind = Logind::start(&bus);
    logind.say(&format!("add mine {ME}"));
    let news = heard.recv_timeout(Duration::from_secs(8));
    assert_eq!(news, Ok(Present), "it asks again after 5 s");
    drop(logind);
    assert_eq!(next(&heard), Some(Unknown));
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
