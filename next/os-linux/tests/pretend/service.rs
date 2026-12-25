//! A real service in processes of its own, with folders of its own.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;
use serde_json::Value;
use tempfile::TempDir;

use super::{unique, wait_until, Eyes, Pretend, LIMIT};

pub const KEYRX: &str = env!("CARGO_BIN_EXE_keyrx");

/// The program with faults; Cargo builds examples beside the tests.
pub fn faulty() -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let target = test.parent().unwrap().parent().unwrap();
    target.join("examples/faulty")
}

pub struct Service {
    program: PathBuf,
    pub folder: TempDir,
    pub watchdog: Child,
    output: String,
}

pub fn rules(rules: &str) -> String {
    format!("version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n{rules}\n")
}

impl Service {
    /// Starts a service for `keyboard` with this profile, kept, and waits
    /// until it holds the keyboard.
    pub fn start(keyboard: &Pretend, profile: &str) -> Self {
        Self::with(KEYRX.as_ref(), keyboard, profile, &[])
    }

    pub fn with(program: &Path, keyboard: &Pretend, profile: &str, options: &[&str]) -> Self {
        let service = Self::new(program, keyboard, options);
        service.profile("first", profile);
        service.use_and_keep("first");
        service.wait_until_held();
        service
    }

    /// Starts one without a profile.
    pub fn new(program: &Path, keyboard: &Pretend, options: &[&str]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("profiles")).unwrap();
        let output = unique("out");
        let watchdog = run(program, folder.path(), &output, &keyboard.name, options);
        let service = Self {
            program: program.to_owned(),
            folder,
            watchdog,
            output,
        };
        service.wait_until_there();
        service
    }

    /// Starts it again after it ended, with the same folders.
    pub fn again(&mut self, keyboard: &Pretend, options: &[&str]) {
        let (program, folder) = (&self.program, self.folder.path());
        self.watchdog = run(program, folder, &self.output, &keyboard.name, options);
        self.wait_until_there();
    }

    fn wait_until_there(&self) {
        wait_until("the service", || self.ask(&["status"]).status.success());
    }

    pub fn profile(&self, name: &str, text: &str) {
        self.file(&format!("{name}.toml"), text);
    }

    /// Puts a file into the folder of profiles.
    pub fn file(&self, name: &str, text: &str) {
        let file = self.folder.path().join("profiles").join(name);
        std::fs::write(file, text).unwrap();
    }

    pub fn command(&self, words: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command.args(words).arg("--json").stdin(Stdio::null());
        in_folder(&mut command, self.folder.path());
        command
    }

    pub fn ask(&self, words: &[&str]) -> Output {
        self.command(words).output().unwrap()
    }

    /// The answer in `ok`; anything else fails the test.
    pub fn ok(&self, words: &[&str]) -> Value {
        let output = self.ask(words);
        let text = String::from_utf8(output.stdout).unwrap();
        let answer: Value = serde_json::from_str(&text).unwrap();
        assert!(!answer["ok"].is_null(), "{words:?}: {answer}");
        answer["ok"].clone()
    }

    pub fn use_and_keep(&self, name: &str) {
        let mut trial = self.command(&["profiles", "use", name]);
        let mut trial = trial.stdout(Stdio::null()).spawn().unwrap();
        wait_until("the trial", || {
            !self.ok(&["status"])["trial_seconds_left"].is_null()
        });
        self.ok(&["profiles", "keep"]);
        wait_until("the trial to end", || trial.try_wait().unwrap().is_some());
        assert!(trial.wait().unwrap().success());
    }

    /// Begins a recording as a person does it, on `keyboard`.
    pub fn record(&self, keyboard: &mut Pretend) {
        let mut asking = self.command(&["record", "on"]);
        let mut asking = asking.stdout(Stdio::null()).spawn().unwrap();
        wait_until("the question", || {
            !self.ok(&["status"])["record_seconds_left"].is_null()
        });
        ["Enter", "Space"].iter().for_each(|k| keyboard.down(k));
        wait_until("the recording", || asking.try_wait().unwrap().is_some());
        ["Enter", "Space"].iter().for_each(|k| keyboard.up(k));
        assert!(asking.wait().unwrap().success());
        assert_eq!(self.ok(&["status"])["recording"], true);
    }

    pub fn mode(&self) -> String {
        self.ok(&["status"])["mode"].as_str().unwrap().to_owned()
    }

    pub fn held(&self) -> u64 {
        let output = self.ask(&["status"]);
        let answer: Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
        answer["ok"]["keyboards_held"].as_u64().unwrap_or(0)
    }

    pub fn wait_until_held(&self) -> Duration {
        wait_until("the keyboard to be held", || self.held() == 1)
    }

    /// Eyes on what it sends. It goes nowhere else.
    pub fn output(&self) -> Eyes {
        Eyes::on(&self.output_name(), true)
    }

    pub fn output_name(&self) -> String {
        format!("keyrx-out-{}", self.output)
    }

    /// The process that handles keys.
    pub fn worker(&self) -> Pid {
        let id = self.watchdog.id();
        let children = format!("/proc/{id}/task/{id}/children");
        let mut worker = None;
        wait_until("the worker", || {
            let text = std::fs::read_to_string(&children).unwrap_or_default();
            worker = text.split_whitespace().next().and_then(|p| p.parse().ok());
            worker.is_some()
        });
        Pid::from_raw(worker.unwrap())
    }

    pub fn signal(&self, to: Pid, signal: Signal) -> Instant {
        kill(to, signal).unwrap();
        Instant::now()
    }

    pub fn watchdog_pid(&self) -> Pid {
        Pid::from_raw(self.watchdog.id().cast_signed())
    }

    /// Asks it to end and waits for that.
    pub fn stop(&mut self) {
        self.ok(&["stop"]);
        wait_until("the end", || self.watchdog.try_wait().unwrap().is_some());
        assert!(self.watchdog.wait().unwrap().success());
    }

    /// All it said on standard error.
    pub fn said(&self) -> String {
        std::fs::read_to_string(self.folder.path().join("said")).unwrap()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        // The worker ends with it, which has its own test.
        let _ = self.watchdog.kill();
        let _ = self.watchdog.wait();
    }
}

fn in_folder(command: &mut Command, folder: &Path) {
    command
        .env("KEYRX_SOCKET", folder.join("run/control.sock"))
        .env("KEYRX_PROFILES", folder.join("profiles"))
        .env("KEYRX_STATE", folder.join("state"));
}

fn run(program: &Path, folder: &Path, output: &str, keyboard: &str, options: &[&str]) -> Child {
    let said = std::fs::File::options()
        .append(true)
        .create(true)
        .open(folder.join("said"));
    let mut command = Command::new(program);
    in_folder(&mut command, folder);
    command
        // There is no logind in the container.
        .args(["run", "--record-without-logind", "--device", keyboard])
        // Like a job of a shell, and not in the group of the test.
        .process_group(0)
        .args(options)
        .env("KEYRX_OUTPUT_NAME", output)
        .stdin(Stdio::null())
        .stderr(said.unwrap());
    command.spawn().unwrap()
}

/// Types on `keyboard` until another program sees it directly, and returns how
/// long that took.
pub fn until_plain(keyboard: &mut Pretend, eyes: &mut Eyes, since: Instant) -> Duration {
    eyes.typed();
    loop {
        keyboard.tap("F13");
        if !eyes.look().is_empty() {
            return since.elapsed();
        }
        assert!(since.elapsed() < LIMIT, "the keyboard does not come back");
        std::thread::sleep(Duration::from_micros(200));
    }
}
