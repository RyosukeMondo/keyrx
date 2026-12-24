//! Safety layers 3 and 5: a second process that watches the first.
//!
//! `keyrx run` is the watchdog. It starts the process that handles keys (the
//! worker) and holds the reading end of a pipe on which the key loop itself
//! writes a byte in every round, at least four times within the limit.
//!
//! - No byte for too long: the worker is killed. The kernel then gives the
//!   keyboards back and releases what was down. It is started again.
//! - The worker ends by itself: started again as well.
//! - It ended badly three times in a row: it is started without touching a
//!   keyboard. The count is in a file, so it survives the watchdog, too.
//! - The watchdog ends: the pipe breaks, the worker sees it in its next round
//!   and ends. On Linux the kernel kills it at the same moment.

use std::io::Read;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;

use crate::notify::Notify;
use crate::profiles::replace;

/// After this many crashes in a row the worker must not touch a keyboard.
pub const TOO_MANY: u32 = 3;

/// Exit code of a worker that cannot start and would not be able to next time:
/// `EX_CONFIG` of sysexits.h.
pub const CANNOT_START: u8 = 78;

/// What the loop writes: alive; alive, and a key was handled.
pub const ALIVE: u8 = b'.';
pub const USED: u8 = b'k';

/// The first sign of life may take longer: a profile is read before.
const START: Duration = Duration::from_secs(20);
/// Between a crash and the next start.
const REST: Duration = Duration::from_millis(500);
/// How long a worker may take to stop when asked.
const STOP: Duration = Duration::from_secs(3);

/// How a worker ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ended {
    /// As it was asked to.
    Well,
    CannotStart,
    Crashed,
    Frozen,
}

pub struct Supervisor<C> {
    /// The command that starts a worker, given the crashes before it.
    pub command: C,
    /// The longest time without a sign of life.
    pub freeze: Duration,
    /// This long after the first key a run counts as good.
    pub good: Duration,
    /// Where the crashes are counted.
    pub count: PathBuf,
}

/// Waits for signals and signs of life at once.
struct Watch<'a> {
    child: &'a mut Child,
    life: ChildStdout,
    signals: &'a mut UnixStream,
    notify: &'a Notify,
    freeze: Duration,
    deadline: Instant,
    first_key: Option<Instant>,
    stopping: bool,
}

impl<C: FnMut(u32) -> Command> Supervisor<C> {
    /// Starts workers until one ends as it should. Returns the exit code.
    ///
    /// # Errors
    ///
    /// When no process can be started or watched.
    pub fn run(&mut self) -> Result<u8, String> {
        let mut signals = stop_signals().map_err(|e| format!("signals: {e}"))?;
        let notify = Notify::from_environment();
        loop {
            let crashes = self.crashes();
            // Counted before it happens: whatever ends this run, the power
            // included, does not have to be noticed.
            self.remember(crashes.saturating_add(1));
            let (ended, good) = self.one_run(crashes, &mut signals, &notify)?;
            match ended {
                Ended::Well => {
                    // Whoever switches the computer off does not say that the
                    // crashes are repaired.
                    let repaired = crashes < TOO_MANY || good;
                    self.remember(if repaired { 0 } else { crashes });
                    return Ok(0);
                }
                Ended::CannotStart => {
                    self.remember(crashes);
                    return Ok(CANNOT_START);
                }
                Ended::Crashed => say("the service crashed; the keyboard is free"),
                Ended::Frozen => say("the service was frozen and is ended; the keyboard is free"),
            }
            if asked_to_stop(&mut signals, REST) {
                return Ok(0);
            }
        }
    }

    fn crashes(&self) -> u32 {
        let text = std::fs::read_to_string(&self.count).unwrap_or_default();
        text.trim().parse().unwrap_or(0)
    }

    fn remember(&self, crashes: u32) {
        if let Err(e) = replace(&self.count, &crashes.to_string()) {
            say(&format!("crashes cannot be counted: {e}"));
        }
    }

    /// How it ended, and whether it was a good run.
    fn one_run(
        &mut self,
        crashes: u32,
        signals: &mut UnixStream,
        notify: &Notify,
    ) -> Result<(Ended, bool), String> {
        let mut command = (self.command)(crashes);
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        command.env_remove("NOTIFY_SOCKET");
        let mut child = command.spawn().map_err(|e| format!("starting: {e}"))?;
        let Some(life) = child.stdout.take() else {
            return Err("the worker has no pipe".into());
        };
        let mut watch = Watch {
            child: &mut child,
            life,
            signals,
            notify,
            freeze: self.freeze,
            deadline: Instant::now() + START,
            first_key: None,
            stopping: false,
        };
        let mut good = false;
        let ended = loop {
            if let Some(ended) = watch.round()? {
                break ended;
            }
            if !good && watch.first_key.is_some_and(|at| at.elapsed() >= self.good) {
                good = true;
                // The next crash is the first again.
                self.remember(1);
            }
        };
        Ok((ended, good))
    }
}

impl Watch<'_> {
    /// Waits for one thing to happen. `Some` when the worker has ended.
    fn round(&mut self) -> Result<Option<Ended>, String> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        // One more, so that it is not too early by a fraction.
        let wait = u16::try_from(left.as_millis() + 1).unwrap_or(u16::MAX);
        let asked = Instant::now();
        let mut fds = [
            PollFd::new(self.life.as_fd(), PollFlags::POLLIN),
            PollFd::new(self.signals.as_fd(), PollFlags::POLLIN),
        ];
        match poll(&mut fds, PollTimeout::from(wait)) {
            Ok(_) | Err(nix::errno::Errno::EINTR) => {}
            Err(e) => return Err(format!("watching: {e}")),
        }
        let [life, signals] = fds.map(|fd| fd.any().unwrap_or(false));
        if signals && !self.stopping {
            let _ = self.signals.read(&mut [0; 16]);
            self.stop();
        }
        if life {
            return self.sign_of_life();
        }
        // If this process did not run either (the whole computer was stopped),
        // the worker gets its time again.
        let overslept = asked.elapsed() > Duration::from_millis(u64::from(wait)) + self.freeze / 4;
        if overslept {
            self.deadline = Instant::now() + self.freeze;
        } else if Instant::now() >= self.deadline {
            self.child.kill().map_err(|e| format!("ending: {e}"))?;
            self.wait()?;
            return Ok(Some(if self.stopping {
                Ended::Well
            } else {
                Ended::Frozen
            }));
        }
        Ok(None)
    }

    fn sign_of_life(&mut self) -> Result<Option<Ended>, String> {
        let mut bytes = [0; 64];
        let read = self.life.read(&mut bytes).unwrap_or(0);
        let Some(bytes) = bytes.get(..read).filter(|b| !b.is_empty()) else {
            return self.wait().map(Some);
        };
        if self.first_key.is_none() && bytes.contains(&USED) {
            self.first_key = Some(Instant::now());
        }
        if !self.stopping {
            self.deadline = Instant::now() + self.freeze;
        }
        self.notify.say("READY=1\nWATCHDOG=1");
        Ok(None)
    }

    fn stop(&mut self) {
        self.notify.say("STOPPING=1");
        self.stopping = true;
        self.deadline = Instant::now() + STOP;
        if let Ok(pid) = i32::try_from(self.child.id()) {
            // If it is gone already, the pipe says so.
            let _ = kill(Pid::from_raw(pid), Signal::SIGTERM);
        }
    }

    fn wait(&mut self) -> Result<Ended, String> {
        let status = self.child.wait().map_err(|e| format!("waiting: {e}"))?;
        Ok(match status.code() {
            Some(0) => Ended::Well,
            Some(code) if code == i32::from(CANNOT_START) => Ended::CannotStart,
            _ if self.stopping => Ended::Well,
            _ => Ended::Crashed,
        })
    }
}

/// Becomes readable when somebody asks this process to stop.
pub(crate) fn stop_signals() -> std::io::Result<UnixStream> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let (read, write) = UnixStream::pair()?;
    for signal in [SIGTERM, SIGINT, SIGHUP] {
        signal_hook::low_level::pipe::register(signal, write.try_clone()?)?;
    }
    Ok(read)
}

fn asked_to_stop(signals: &mut UnixStream, within: Duration) -> bool {
    let asked = signals.set_read_timeout(Some(within));
    asked.is_ok() && signals.read(&mut [0; 16]).is_ok_and(|n| n > 0)
}

/// Messages go to standard error, which systemd writes to its journal. They
/// never contain keys.
pub(crate) fn say(message: &str) {
    eprintln!("keyrx: {message}");
}
