//! The process that handles keys.

use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsFd;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use keyrx_engine::Micros;
use nix::fcntl::{fcntl, FcntlArg, OFlag};

use crate::answers::Answers;
use crate::beat::Beat;
use crate::load::Loader;
use crate::options::{Folders, RunOptions};
use crate::orders::{Desk, Order};
use crate::profiles::{Kept, Profiles};
use crate::supervise::{say, stop_signals, ALIVE, CANNOT_START, TOO_MANY, USED};
use crate::{control, End, Os, Service, Setup};

/// Writes to the pipe of the watchdog.
struct Pipe {
    pipe: File,
    every: Micros,
    next: Micros,
    said_used: bool,
}

impl Pipe {
    /// The standard output is the pipe. It must not block: a watchdog that is
    /// stopped itself would freeze the keys.
    fn new(freeze: Duration) -> std::io::Result<Self> {
        use std::os::fd::AsRawFd;
        let pipe = File::from(std::io::stdout().as_fd().try_clone_to_owned()?);
        let flags = OFlag::from_bits_retain(fcntl(pipe.as_raw_fd(), FcntlArg::F_GETFL)?);
        let flags = flags | OFlag::O_NONBLOCK;
        fcntl(pipe.as_raw_fd(), FcntlArg::F_SETFL(flags))?;
        Ok(Self {
            pipe,
            every: Micros::try_from(freeze.as_micros() / 4).unwrap_or(Micros::MAX),
            next: 0,
            said_used: false,
        })
    }
}

impl Beat for Pipe {
    fn beat(&mut self, now: Micros, used: bool) -> bool {
        if now < self.next && used == self.said_used {
            return true;
        }
        self.next = now.saturating_add(self.every);
        let sign = if used { USED } else { ALIVE };
        match self.pipe.write(&[sign]) {
            Ok(1..) => {
                self.said_used = used;
                true
            }
            Ok(0) => false,
            // Full: the watchdog does not read now, but it is there.
            Err(e) => matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted),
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
    std::thread::spawn(move || {
        while signals.read(&mut [0; 16]).is_ok_and(|n| n > 0) {
            desk.give(Order::Stop);
        }
    });
    Ok(())
}

pub fn work<O: Os>(
    open: impl FnOnce() -> Result<O, crate::os::OsError>,
    loader: Arc<dyn Loader>,
    folders: &Folders,
    options: &RunOptions,
    crashes: u32,
) -> ExitCode {
    end_on_panic();
    match run(open, loader, folders, options, crashes) {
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
    folders: &Folders,
    options: &RunOptions,
    crashes: u32,
) -> Result<Ended, String> {
    let choice = options.choice()?;
    let socket = folders.socket()?;
    let pipe = Pipe::new(options.freeze()).map_err(|e| e.to_string())?;
    let limit = Duration::from_millis(options.load_ms);
    let profiles = Profiles::new(folders.profiles()?, Arc::clone(&loader), limit);
    let kept = Kept::new(&folders.state()?, loader);
    let (profile, mut notes) = kept.read(&profiles);
    let pass_through = crashes >= TOO_MANY;
    if pass_through {
        notes.push(format!(
            "the service crashed {crashes} times in a row, so it touches no keyboard; \
             `keyrx resume` tries again"
        ));
    }
    notes.iter().for_each(|note| say(note));
    let listener = control::open(&socket)?;
    let os = open().map_err(|e| e.0)?;
    let (desk, orders) = Desk::new(os.waker());
    stop_when_asked(desk.clone()).map_err(|e| e.to_string())?;
    let setup = Setup {
        choice,
        profile,
        trial: options.trial_ms.saturating_mul(1000),
        crashes,
        pass_through,
        notes,
    };
    let mut service = match Service::new(os, pipe, orders, setup) {
        Ok(service) => service,
        Err(error) => return Ok(Err(error.0)),
    };
    let kept = Mutex::new(kept);
    let answers = Answers {
        desk,
        profiles,
        kept,
    };
    control::serve(listener, Arc::new(answers));
    let ended = service.run().map_err(|e| e.0);
    let _ = std::fs::remove_file(&socket);
    Ok(ended)
}
