//! A bus of its own for a test, with Python programs on it. It needs
//! `dbus-daemon` and Python with `dbus` and `gi` (Debian: python3-dbus,
//! python3-gi); without them the test says so and passes.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use keyrx_host::fake::Limit;

const PYTHON: &str = "/usr/bin/python3";

pub struct Ends(pub Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A bus where everybody may be logind.
pub struct Bus {
    pub address: String,
    _daemon: Ends,
    pub folder: tempfile::TempDir,
    _limit: Limit,
}

pub fn bus() -> Option<Bus> {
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
        _limit: Limit::new(),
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

/// A Python script that takes a line and answers with a line.
pub struct Script {
    pub process: Ends,
    pub answers: Receiver<String>,
}

impl Script {
    pub fn start(bus: &Bus, name: &str, text: &str) -> Self {
        let file = bus.folder.path().join(name);
        std::fs::write(&file, text).unwrap();
        let mut process = Command::new(PYTHON)
            .arg("-I")
            .arg(file)
            .arg(&bus.address)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = BufReader::new(process.stdout.take().unwrap()).lines();
        let (said, answers) = channel();
        std::thread::spawn(move || {
            lines
                .map_while(Result::ok)
                .all(|line| said.send(line).is_ok())
        });
        let process = Ends(process);
        Self { process, answers }
    }

    pub fn hear(&self) -> String {
        self.answers.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    /// Everything it does is done when it says so.
    pub fn done(&self) {
        assert_eq!(self.hear(), "done");
    }

    pub fn say(&mut self, line: &str) {
        writeln!(self.process.0.stdin.as_mut().unwrap(), "{line}").unwrap();
        self.done();
    }
}
