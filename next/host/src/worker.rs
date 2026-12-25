//! The process that handles keys.

use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use keyrx_engine::Micros;
use nix::fcntl::{fcntl, FcntlArg, OFlag};

use crate::answers::Answers;
use crate::beat::{Beat, Sign};
use crate::load::Loader;
use crate::notice::{Notices, Showing};
use crate::options::{Folders, RunOptions};
use crate::orders::{Desk, Order};
use crate::profiles::{Kept, Profiles};
use crate::say::say;
use crate::supervise::{stop_signals, Start, ALIVE, CANNOT_START, TOO_MANY, USED};
use crate::trial::Block;
use crate::{control, End, Os, Service, Setup};

/// Unread bytes that mean: the watchdog does not run. That is five times the
/// limit after which it would have ended this process.
const UNREAD: u64 = 40;

/// Writes to the pipe of the watchdog.
struct Pipe {
    pipe: File,
    every: Micros,
    next: Micros,
    said: Option<Sign>,
}

impl Pipe {
    /// It must not block: a watchdog that is stopped itself would freeze the
    /// keys.
    fn new(pipe: OwnedFd, freeze: Duration) -> std::io::Result<Self> {
        let pipe = File::from(pipe);
        let flags = OFlag::from_bits_retain(fcntl(pipe.as_raw_fd(), FcntlArg::F_GETFL)?);
        let flags = flags | OFlag::O_NONBLOCK;
        fcntl(pipe.as_raw_fd(), FcntlArg::F_SETFL(flags))?;
        Ok(Self {
            pipe,
            every: Micros::try_from(freeze.as_micros() / 4).unwrap_or(Micros::MAX),
            next: 0,
            said: None,
        })
    }

    /// A stopped watchdog (`SIGSTOP`) would not notice if this process froze.
    fn is_read(&self) -> bool {
        rustix::io::ioctl_fionread(&self.pipe).is_ok_and(|unread| unread < UNREAD)
    }
}

impl Beat for Pipe {
    fn beat(&mut self, now: Micros, sign: Sign) -> bool {
        if now < self.next && self.said == Some(sign) {
            return true;
        }
        self.next = now.saturating_add(self.every);
        let used = if sign.used { USED } else { ALIVE };
        match self.pipe.write(&[used, Block::letter(sign.block)]) {
            Ok(1..) => {
                self.said = Some(sign);
                self.is_read()
            }
            Ok(0) => false,
            Err(e) if e.kind() == ErrorKind::Interrupted => true,
            Err(_) => false,
        }
    }

    fn next(&self) -> Micros {
        self.next
    }
}

/// A part of this program that fails must not leave the rest running. The
/// message has no content, only a place.
fn end_on_panic() {
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(ToString::to_string);
        say(&format!(
            "internal error at {}",
            place.as_deref().unwrap_or("?")
        ));
        std::process::abort();
    }));
}

fn stop_when_asked(desk: Desk) -> std::io::Result<()> {
    let mut signals = stop_signals()?;
    std::thread::Builder::new().spawn(move || {
        while signals.read(&mut [0; 16]).is_ok_and(|n| n > 0) {
            desk.give(Order::Stop);
        }
    })?;
    Ok(())
}

/// What goes on beside the keys.
#[derive(Clone, Copy)]
pub struct Watching {
    pub session: crate::session::Watching,
    pub notices: Showing,
}

pub fn work<O: Os>(
    open: impl FnOnce() -> Result<O, crate::os::OsError>,
    loader: Arc<dyn Loader>,
    watching: Watching,
    folders: &Folders,
    options: &RunOptions,
    start: &Start,
) -> ExitCode {
    end_on_panic();
    match run(open, loader, watching, folders, options, start) {
        Ok(Ok(End::Stopped)) => ExitCode::SUCCESS,
        Ok(Ok(End::WatchdogGone)) => {
            say("the watchdog is gone, so the service ends; the keyboard is free");
            ExitCode::FAILURE
        }
        Ok(Err(error)) => {
            say(&error);
            ExitCode::FAILURE
        }
        Err(cannot_start) => {
            say(&cannot_start);
            ExitCode::from(CANNOT_START)
        }
    }
}

type Ended = Result<End, String>;

/// The outer error means that starting again would not help.
fn run<O: Os>(
    open: impl FnOnce() -> Result<O, crate::os::OsError>,
    loader: Arc<dyn Loader>,
    watching: Watching,
    folders: &Folders,
    options: &RunOptions,
    start: &Start,
) -> Result<Ended, String> {
    let choice = options.choice()?;
    let socket = folders.socket()?;
    let out = std::io::stdout().as_fd().try_clone_to_owned();
    let pipe = out.and_then(|out| Pipe::new(out, options.freeze()));
    let pipe = pipe.map_err(|e| e.to_string())?;
    let limit = Duration::from_millis(options.load_ms);
    let profiles = Profiles::new(folders.profiles()?, Arc::clone(&loader), limit);
    let kept = Kept::new(&folders.state()?, loader);
    let (profile, notes) = kept.read(&profiles);
    let mut why_blocked = Vec::new();
    if start.crashes >= TOO_MANY {
        why_blocked.push(format!(
            "the service crashed {} times in a row, so it touches no keyboard; \
             `keyrx resume` tries again",
            start.crashes
        ));
    }
    if let Some(why) = &start.uncounted {
        why_blocked.push(format!(
            "crashes cannot be counted, so no keyboard is touched: {why}; \
             `keyrx resume` uses it anyway"
        ));
    }
    let no_count = !why_blocked.is_empty();
    notes.iter().chain(&why_blocked).for_each(|note| say(note));
    let listener = control::open(&socket)?;
    let os = open().map_err(|e| e.0)?;
    let (desk, orders) = Desk::new(os.waker());
    stop_when_asked(desk.clone()).map_err(|e| e.to_string())?;
    let setup = Setup {
        choice,
        profile,
        trial: options.trial_ms.saturating_mul(1000),
        crashes: start.crashes,
        block: no_count.then_some(Block::Crashes).or(start.block),
        notes,
        why_blocked,
        record_without_session: options.record_without_logind,
    };
    let to = desk.clone();
    let told = move |number, shown| {
        to.give(Order::Noticed(number, shown));
    };
    let notices = Notices::start(watching.notices, told).map_err(|e| e.to_string())?;
    let mut service = match Service::new(os, pipe, orders, setup) {
        Ok(service) => service.with_notices(notices),
        Err(error) => return Ok(Err(error.0)),
    };
    if !options.record_without_logind {
        let desk = desk.clone();
        (watching.session)(Box::new(move |now| desk.give(Order::Session(now))));
    }
    let kept = Mutex::new(kept);
    let answers = Answers {
        desk,
        profiles,
        kept,
    };
    control::serve(listener, Arc::new(answers)).map_err(|e| e.to_string())?;
    let ended = service.run().map_err(|e| e.0);
    let _ = std::fs::remove_file(&socket);
    Ok(ended)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_watchdog_that_does_not_read_never_stops_the_keys() {
        let (read, write) = nix::unistd::pipe().unwrap();
        let (done, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // It starts full, as if nobody had read for hours.
            let mut fill = File::from(write.try_clone().unwrap());
            let mut pipe = Pipe::new(write, Duration::from_secs(2)).unwrap();
            while fill.write(&[b'.'; 512]).is_ok() {}
            let _ = done.send(pipe.beat(0, Sign::default()));
        });
        let goes_on = result.recv_timeout(Duration::from_secs(5));
        assert_eq!(goes_on, Ok(false), "it does not wait, and the loop ends");
        drop(read);
    }

    #[test]
    fn it_goes_on_while_somebody_reads() {
        let (read, write) = nix::unistd::pipe().unwrap();
        let mut pipe = Pipe::new(write, Duration::from_secs(2)).unwrap();
        let beats = (0..100).take_while(|i| pipe.beat(i * 500_000, Sign::default()));
        assert_eq!(beats.count(), 19, "five limits without a reader");
        let mut read = File::from(read);
        let _ = read.read(&mut [0; 100]).unwrap();
        assert!(pipe.beat(60_000_000, Sign::default()));
        let sign = Sign {
            used: true,
            block: Some(Block::Emergency),
        };
        assert!(pipe.beat(60_000_001, sign), "a change is said at once");
    }
}
