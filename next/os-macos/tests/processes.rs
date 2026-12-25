//! Watchdog and worker as real processes. The keyboard is a pretended one
//! (`examples/pretend.rs`); the last tests start the program itself and tell it
//! to use a keyboard that does not exist, so it touches nothing.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use keyrx_host::fake::Limit;

const REAL: &str = env!("CARGO_BIN_EXE_keyrx-macos");
const FREEZE: Duration = Duration::from_millis(600);

fn pretend() -> PathBuf {
    let this = std::env::current_exe().unwrap();
    let built = this.parent().unwrap().parent().unwrap();
    let program = built.join("examples/pretend");
    assert!(
        program.is_file(),
        "run `cargo test -p keyrx-os-macos` as a whole"
    );
    program
}

struct Running {
    program: PathBuf,
    watchdog: Child,
    folder: tempfile::TempDir,
    _limit: Limit,
}

fn signal(name: &str, pid: u32) {
    let mut kill = Command::new("/bin/kill");
    let done = kill.args([name, &pid.to_string()]).stderr(Stdio::null());
    done.status().unwrap();
}

fn until<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn is_alive(pid: u32) -> bool {
    let ps = Command::new("/bin/ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output();
    let state = String::from_utf8(ps.unwrap().stdout).unwrap();
    !state.trim().is_empty() && !state.contains('Z')
}

fn command(program: &Path, folder: &Path) -> Command {
    let mut command = Command::new(program);
    let place = |name| folder.join(name);
    command.env("KEYRX_PRETEND", folder);
    command.arg("--socket").arg(place("sock"));
    command.arg("--profiles").arg(place("profiles"));
    command.arg("--state").arg(place("state"));
    command
}

impl Running {
    fn start(program: PathBuf, keyboards: &[&str]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("profiles")).unwrap();
        let rules = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nA = \"LShift\"\n";
        std::fs::write(folder.path().join("profiles/p.toml"), rules).unwrap();
        let mut run = command(&program, folder.path());
        let freeze = FREEZE.as_millis().to_string();
        run.args(["run", "--freeze-ms", &freeze]).args(keyboards);
        let watchdog = run
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let running = Self {
            program,
            watchdog,
            folder,
            _limit: Limit::new(),
        };
        until("it answers", || {
            running.ask(&["status"]).status.success().then_some(())
        });
        running
    }

    /// With the rule and a finger on A.
    fn holding() -> Self {
        let running = Self::start(pretend(), &["--all-keyboards"]);
        let using = command(&running.program, running.folder.path())
            .args(["profiles", "use", "p"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut using = using.unwrap();
        until("it is kept", || {
            running
                .ask(&["profiles", "keep"])
                .status
                .success()
                .then_some(())
        });
        using.wait().unwrap();
        running.press();
        running
    }

    /// Before that a key passes as it is printed.
    fn has_the_keyboard(&self) -> bool {
        let said = self.ask(&["--json", "status"]).stdout;
        let status: serde_json::Value = serde_json::from_slice(&said).unwrap_or_default();
        status.pointer("/ok/keyboards_held") != Some(&0.into())
            && status.pointer("/ok/mode") == Some(&"remapping".into())
    }

    fn press(&self) {
        until("it has the keyboard", || {
            self.has_the_keyboard().then_some(())
        });
        // In one step: the other side reads the file as soon as it is there.
        let at = |name| self.folder.path().join(name);
        std::fs::write(at("hands.new"), "+A").unwrap();
        std::fs::rename(at("hands.new"), at("hands")).unwrap();
        until("Shift is down", || {
            self.said("typed").contains("+LShift").then_some(())
        });
    }

    fn ask(&self, words: &[&str]) -> Output {
        command(&self.program, self.folder.path())
            .args(words)
            .output()
            .unwrap()
    }

    fn said(&self, file: &str) -> String {
        std::fs::read_to_string(self.folder.path().join(file)).unwrap_or_default()
    }

    fn worker(&self) -> u32 {
        until("there is a worker", || {
            let parent = self.watchdog.id().to_string();
            let found = Command::new("/usr/bin/pgrep")
                .args(["-P", &parent])
                .output();
            String::from_utf8(found.unwrap().stdout)
                .unwrap()
                .trim()
                .parse()
                .ok()
        })
    }

    /// The watchdog cleans up after `worker`, and the next one works.
    fn comes_back_after(&self, worker: u32) {
        until("the watchdog releases Shift", || {
            self.said("watchdog").contains("back -LShift").then_some(())
        });
        assert!(!is_alive(worker));
        std::fs::remove_file(self.folder.path().join("typed")).unwrap();
        until("the next one answers", || {
            self.ask(&["status"]).status.success().then_some(())
        });
        assert_ne!(self.worker(), worker);
        self.press();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        signal("-CONT", self.watchdog.id());
        signal("-TERM", self.watchdog.id());
        let _ = self.watchdog.wait();
    }
}

#[test]
fn a_worker_that_is_killed_leaves_nothing_down_and_comes_back() {
    let running = Running::holding();
    let worker = running.worker();
    signal("-KILL", worker);
    running.comes_back_after(worker);
}

#[test]
fn a_worker_that_freezes_is_ended_within_the_limit() {
    let running = Running::holding();
    let (worker, start) = (running.worker(), Instant::now());
    signal("-STOP", worker);
    until("it is ended", || (!is_alive(worker)).then_some(()));
    assert!(start.elapsed() < FREEZE * 4, "{:?}", start.elapsed());
    running.comes_back_after(worker);
}

#[test]
fn without_a_watchdog_the_worker_ends_and_releases_its_keys() {
    let running = Running::holding();
    let worker = running.worker();
    signal("-KILL", running.watchdog.id());
    until("the worker ends", || (!is_alive(worker)).then_some(()));
    assert!(running.said("typed").contains("-LShift"));
}

/// macOS does not tell the writer of a pipe that nobody reads.
#[test]
fn a_watchdog_that_stands_still_is_noticed() {
    let running = Running::holding();
    let worker = running.worker();
    signal("-STOP", running.watchdog.id());
    until("the worker ends", || (!is_alive(worker)).then_some(()));
    assert!(running.said("typed").contains("-LShift"));
}

#[test]
fn asked_to_stop_both_end_in_order() {
    let mut running = Running::holding();
    let worker = running.worker();
    signal("-TERM", running.watchdog.id());
    assert!(running.watchdog.wait().unwrap().success());
    assert!(!is_alive(worker));
    assert!(running.said("typed").contains("-LShift"));
    assert!(!running.folder.path().join("sock").exists());
}

#[test]
fn the_program_itself_starts_answers_and_stops() {
    let nothing = ["--device", "no such keyboard, for a test"];
    let mut running = Running::start(REAL.into(), &nothing);
    let status = running.ask(&["--json", "status"]);
    let status: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    let held = status.pointer("/ok/keyboards_held").unwrap();
    assert_eq!(held, 0, "{status}");
    assert!(running.ask(&["--json", "devices"]).status.success());
    let second = running.ask(&["run", "--all-keyboards"]);
    assert!(!second.status.success(), "the folder is in use");
    assert!(running.ask(&["stop"]).status.success());
    assert!(running.watchdog.wait().unwrap().success());
}

#[test]
fn a_worker_without_a_watchdog_does_not_start() {
    let folder = tempfile::tempdir().unwrap();
    let folders = r#"{"socket":"/nowhere","profiles":"/nowhere","state":"/nowhere"}"#;
    let options = r#"{"devices":["no such keyboard"],"all_keyboards":false,"trial_ms":1,
        "freeze_ms":1000,"good_ms":1,"load_ms":1,"beside":[],"record_without_logind":false}"#;
    let start = r#"{"crashes":0,"uncounted":null,"block":null}"#;
    let settings = format!("[{folders},{options}]");
    let mut worker = command(Path::new(REAL), folder.path());
    let done = worker.args(["worker", start, &settings]).output().unwrap();
    let said = String::from_utf8(done.stderr).unwrap();
    assert!(said.contains("started by `keyrx run` only"), "{said}");
    assert!(!done.status.success());
}
