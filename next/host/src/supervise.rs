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
//!   keyboard. The count is kept here and in a file, so it survives the
//!   watchdog, too. If the file cannot be written, no keyboard is touched.
//! - Another program held it up (the platform says so): started again and not
//!   counted, but not without end.
//! - A pause or the emergency keys: the loop says so on the pipe, and the next
//!   worker begins with it.
//!
//! Nothing in a terminal stops it: Ctrl+Z is ignored, since a stopped worker
//! would hold the keyboard for ever, and Ctrl+C, Ctrl+\ and closing the terminal
//! end it properly.
//! - The watchdog ends: the pipe breaks, the worker sees it in its next round
//!   and ends. On Linux the kernel kills it at the same moment.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::beat::{HANGS, STOPPING, USED};
use crate::files::replace;
use crate::platform::Platform;
use crate::protocol::Reason;
use crate::say::say;
use crate::trial::Block;

/// After this many crashes in a row the worker must not touch a keyboard.
pub const TOO_MANY: u32 = 3;

/// So many ends in a row are put down to another program that holds the worker
/// up. Then they count: the fault may be here after all.
const TOO_MANY_EXCUSES: u32 = 10;

/// Exit code of a worker that cannot start and would not be able to next time:
/// `EX_CONFIG` of sysexits.h.
pub const CANNOT_START: u8 = 78;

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

/// What a worker has to know at its start.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Start {
    /// Crashes in a row before it.
    pub crashes: u32,
    /// Why crashes cannot be counted in the file, if so.
    pub uncounted: Option<String>,
    /// How often a worker had to be started again since `keyrx run`, and why
    /// the last time.
    #[serde(default)]
    pub again: Option<(u32, String)>,
    /// What the worker before it was told to do.
    pub block: Option<Block>,
}

pub struct Supervisor<C> {
    command: C,
    freeze: Duration,
    good: Duration,
    crashes: File,
    block: File,
    news: Receiver<News>,
    tell: Sender<News>,
    workers: u64,
    platform: &'static dyn Platform,
}

/// Remembers one word for after a crash of the watchdog.
struct File(PathBuf);

impl File {
    fn read(&self) -> String {
        let text = std::fs::read_to_string(&self.0).unwrap_or_default();
        text.trim().to_owned()
    }

    fn write(&self, text: &str) -> Result<(), String> {
        replace(&self.0, text).map_err(|e| format!("{}: {e}", self.0.display()))
    }
}

/// What the watchdog waits for.
enum News {
    /// Signs of life of the worker with this number.
    Life(u64, Vec<u8>),
    /// Its pipe is closed.
    Gone(u64),
    /// Somebody asks this process to stop.
    Stop,
}

/// Follows one worker.
struct Watch<'a> {
    child: &'a mut Child,
    number: u64,
    /// What the loop said last.
    block: Option<Block>,
    block_file: &'a File,
    news: &'a Receiver<News>,
    platform: &'static dyn Platform,
    freeze: Duration,
    deadline: Instant,
    first_key: Option<Instant>,
    stopping: bool,
    /// It said that it ends because its loop hangs.
    hangs: bool,
}

impl<C: FnMut(&Start) -> Command> Supervisor<C> {
    /// `command` starts a worker. `freeze`: the longest time without a sign of
    /// life. `good`: this long after its first key a run counts as good.
    /// `state`: a folder of its own.
    ///
    /// # Errors
    ///
    /// When it cannot listen for signals.
    pub fn new(
        command: C,
        freeze: Duration,
        good: Duration,
        state: &Path,
        platform: &'static dyn Platform,
    ) -> Result<Self, String> {
        let (tell, news) = channel();
        let stop = tell.clone();
        let stop = Box::new(move || {
            let _ = stop.send(News::Stop);
        });
        let heard = platform.when_asked_to_stop(stop);
        heard.map_err(|e| format!("signals: {e}"))?;
        Ok(Self {
            command,
            freeze,
            good,
            crashes: File(state.join("crashes")),
            block: File(state.join("block")),
            news,
            tell,
            workers: 0,
            platform,
        })
    }

    /// Starts workers until one ends as it should. Returns the exit code.
    ///
    /// # Errors
    ///
    /// When no process can be started or watched.
    pub fn run(&mut self) -> Result<u8, String> {
        let letter = self.block.read().bytes().next();
        let mut start = Start {
            crashes: self.crashes.read().parse().unwrap_or(0),
            uncounted: None,
            again: None,
            block: letter.and_then(Block::of_letter).flatten(),
        };
        let mut excuses = 0;
        loop {
            // Counted before it happens: whatever ends this run, the power
            // included, does not have to be noticed.
            let after = start.crashes.saturating_add(1);
            start.uncounted = self.crashes.write(&after.to_string()).err();
            let (ended, good) = self.one_run(&mut start)?;
            match ended {
                Ended::Well => {
                    // Whoever switches the computer off does not say that the
                    // crashes are repaired.
                    let repaired = start.crashes < TOO_MANY || good;
                    self.remember(if repaired { 0 } else { start.crashes });
                    let _ = std::fs::remove_file(&self.block.0);
                    return Ok(0);
                }
                Ended::CannotStart => {
                    self.remember(start.crashes);
                    return Ok(CANNOT_START);
                }
                Ended::Crashed => say("the service crashed; the keyboard is free"),
                Ended::Frozen => say("the service was frozen and is ended; the keyboard is free"),
            }
            let mut why = match ended {
                Ended::Frozen => "it was frozen",
                _ => "it crashed",
            };
            excuses = if good { 0 } else { excuses };
            let excused = excuses < TOO_MANY_EXCUSES && self.platform.held_up_by_another();
            if excused {
                excuses += 1;
                why = "another program with a keyboard hook was too slow";
                say("another program that listens to all keys was too slow; this is not counted as a crash");
            }
            let before_it = start.crashes;
            start.crashes = match (good, excused) {
                (true, excused) => u32::from(!excused),
                (false, true) => start.crashes,
                (false, false) => after,
            };
            let before = start.again.take().map_or(0, |(times, _)| times);
            start.again = Some((before.saturating_add(1), why.to_owned()));
            if asked_to_stop(&self.news, REST) {
                // Everything ends, and the worker was the first: no crash.
                self.remember(if good { 0 } else { before_it });
                return Ok(0);
            }
        }
    }

    fn remember(&self, crashes: u32) {
        if let Err(e) = self.crashes.write(&crashes.to_string()) {
            say(&format!("crashes cannot be counted: {e}"));
        }
    }

    /// How it ended, and whether it was a good run.
    fn one_run(&mut self, start: &mut Start) -> Result<(Ended, bool), String> {
        let mut command = (self.command)(start);
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        self.platform.starting(&mut command);
        let mut child = command.spawn().map_err(|e| format!("starting: {e}"))?;
        let Some(life) = child.stdout.take() else {
            return Err("the worker has no pipe".into());
        };
        self.workers += 1;
        let heard = listen(life, self.workers, self.tell.clone());
        if let Err(e) = heard {
            let _ = child.kill();
            return Err(format!("no thread to watch: {e}"));
        }
        let mut watch = Watch {
            child: &mut child,
            block: start.block,
            block_file: &self.block,
            number: self.workers,
            news: &self.news,
            platform: self.platform,
            freeze: self.freeze,
            deadline: Instant::now() + START,
            first_key: None,
            stopping: false,
            hangs: false,
        };
        let mut good = false;
        let ended = loop {
            match watch.round() {
                Ok(None) => {}
                Ok(Some(ended)) => break Ok(ended),
                Err(e) => {
                    let _ = watch.child.kill();
                    break Err(e);
                }
            }
            if !good && watch.first_key.is_some_and(|at| at.elapsed() >= self.good) {
                good = true;
                // The next crash is the first again.
                if let Err(e) = self.crashes.write("1") {
                    say(&format!("crashes cannot be counted: {e}"));
                }
            }
        };
        start.block = watch.block;
        self.platform.cleared();
        ended.map(|ended| (ended, good))
    }
}

impl Watch<'_> {
    /// Waits for one thing to happen. `Some` when the worker has ended.
    fn round(&mut self) -> Result<Option<Ended>, String> {
        let asked = Instant::now();
        let left = self.deadline.saturating_duration_since(asked);
        match self.news.recv_timeout(left) {
            Ok(News::Life(number, bytes)) if number == self.number => {
                self.sign_of_life(&bytes);
                return Ok(None);
            }
            Ok(News::Gone(number)) if number == self.number => return self.wait().map(Some),
            Ok(News::Stop) if !self.stopping => self.stop(),
            // Of a worker before this one.
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("nothing to watch".into()),
        }
        // If this process did not run either (the whole computer was stopped),
        // the worker gets its time again.
        let overslept = asked.elapsed() > left + self.freeze / 4;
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

    fn sign_of_life(&mut self, bytes: &[u8]) {
        for block in bytes.iter().filter_map(|b| Block::of_letter(*b)) {
            self.remember(block);
        }
        if self.first_key.is_none() && bytes.contains(&USED) {
            self.first_key = Some(Instant::now());
        }
        self.hangs |= bytes.contains(&HANGS);
        if bytes.contains(&STOPPING) && !self.stopping {
            self.stopping = true;
            self.deadline = Instant::now() + STOP;
        }
        if !self.stopping {
            self.deadline = Instant::now() + self.freeze;
        }
        self.platform.watching();
    }

    /// The loop has no time for files and messages, so it is done here.
    fn remember(&mut self, block: Option<Block>) {
        if block == self.block {
            return;
        }
        self.block = block;
        match block {
            Some(Block::Emergency) => {
                say("the emergency keys were pressed: no keyboard is used until `keyrx resume`");
            }
            Some(Block::KeysLost) => say(&Reason::KeysLost.to_string()),
            _ => {}
        }
        let letter = char::from(Block::letter(block));
        if let Err(e) = self.block_file.write(&letter.to_string()) {
            say(&format!("a pause would not survive the watchdog: {e}"));
        }
    }

    fn stop(&mut self) {
        self.stopping = true;
        self.deadline = Instant::now() + STOP;
        self.platform.ask_to_stop(self.child);
    }

    fn wait(&mut self) -> Result<Ended, String> {
        let status = self.child.wait().map_err(|e| format!("waiting: {e}"))?;
        Ok(match status.code() {
            Some(0) => Ended::Well,
            Some(code) if code == i32::from(CANNOT_START) => Ended::CannotStart,
            _ if self.stopping => Ended::Well,
            _ if self.hangs => Ended::Frozen,
            _ => Ended::Crashed,
        })
    }
}

/// Passes on what the worker writes, until its pipe is closed.
fn listen(mut life: ChildStdout, number: u64, news: Sender<News>) -> std::io::Result<()> {
    std::thread::Builder::new().spawn(move || {
        let mut bytes = [0; 64];
        while let Some(read) = life.read(&mut bytes).ok().filter(|n| *n > 0) {
            let bytes = bytes.get(..read).unwrap_or_default().to_vec();
            if news.send(News::Life(number, bytes)).is_err() {
                return;
            }
        }
        let _ = news.send(News::Gone(number));
    })?;
    Ok(())
}

fn asked_to_stop(news: &Receiver<News>, within: Duration) -> bool {
    let end = Instant::now() + within;
    while let Ok(news) = news.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if matches!(news, News::Stop) {
            return true;
        }
    }
    false
}
