//! The process that handles keys.

use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::answers::Answers;
use crate::load::Loader;
use crate::options::{Folders, RunOptions};
use crate::orders::{Desk, Order};
use crate::platform::Platform;
use crate::profiles::{Kept, Profiles};
use crate::say::say;
use crate::session::Watching;
use crate::supervise::{Start, CANNOT_START, TOO_MANY};
use crate::trial::Block;
use crate::{control, End, Os, Service, Setup};

/// A part of this program that fails must not leave the rest running. The
/// message has no content, only a place.
fn end_on_panic(platform: &'static dyn Platform) {
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(ToString::to_string);
        say(&format!(
            "internal error at {}",
            place.as_deref().unwrap_or("?")
        ));
        platform.end_at_once();
    }));
}

/// What the program brings to the worker.
pub struct Parts<O> {
    pub open: fn() -> Result<O, crate::os::OsError>,
    pub platform: &'static dyn Platform,
    pub loader: Arc<dyn Loader>,
    pub session: Watching,
}

pub fn work<O: Os>(
    parts: Parts<O>,
    folders: &Folders,
    options: &RunOptions,
    start: &Start,
) -> ExitCode {
    end_on_panic(parts.platform);
    match run(parts, folders, options, start) {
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
    parts: Parts<O>,
    folders: &Folders,
    options: &RunOptions,
    start: &Start,
) -> Result<Ended, String> {
    let Parts {
        open,
        platform,
        loader,
        session,
    } = parts;
    let choice = options.choice()?;
    let socket = folders.socket()?;
    let beat = platform.beat(options.freeze());
    let beat = beat.map_err(|e| e.to_string())?;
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
    let listener = platform.listen(&socket)?;
    let os = open().map_err(|e| e.0)?;
    let (desk, orders) = Desk::new(os.waker());
    let stop = desk.clone();
    let stop = Box::new(move || {
        stop.give(Order::Stop);
    });
    let heard = platform.when_asked_to_stop(stop);
    heard.map_err(|e| e.to_string())?;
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
    let mut service = match Service::new(os, beat, orders, setup) {
        Ok(service) => service,
        Err(error) => return Ok(Err(error.0)),
    };
    if !options.record_without_logind {
        let desk = desk.clone();
        session(Box::new(move |now| desk.give(Order::Session(now))));
    }
    let kept = Mutex::new(kept);
    let answers = Answers {
        desk,
        profiles,
        kept,
    };
    control::serve(listener, Arc::new(answers)).map_err(|e| e.to_string())?;
    let ended = service.run().map_err(|e| e.0);
    // On Windows it is no file.
    let _ = std::fs::remove_file(&socket);
    Ok(ended)
}
