//! The [`Platform`] of macOS, and how the worker opens the keyboard. What macOS
//! has in common with Linux comes from [`Unix`].

use std::io::Result;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use keyrx_engine::Micros;
use keyrx_host::beat::Beat;
use keyrx_host::os::OsError;
use keyrx_host::platform::{Listener, Platform, Stop, Stream};
use keyrx_host::unix::{self, Processes, Unix};

use super::memory::Shared;
use super::{hid, look, machine, sign_in};
use crate::beat::Watched;
use crate::board::Board;
use crate::front::Front;
use crate::machine::Press;
use crate::os::MacOs;
use crate::output::release;
use crate::remappers;

/// What the watchdog does to the computer when a worker is gone. Tests bring
/// functions of their own.
#[derive(Clone, Copy, Debug)]
pub struct Desktop {
    pub send: fn(&[Press]),
    /// Gives the keys back that were borrowed.
    pub give_back: fn(),
}

pub const THE_MAC: Desktop = Desktop {
    send: machine::send,
    give_back: || drop(hid::keyboards(false)),
};

/// What this process shares with the other one of the service.
static SHARED: OnceLock<Shared> = OnceLock::new();

fn shared(make: impl FnOnce() -> Result<Shared>) -> Result<&'static Shared> {
    if let Some(shared) = SHARED.get() {
        return Ok(shared);
    }
    let made = make()?;
    Ok(SHARED.get_or_init(|| made))
}

/// The board of this worker.
///
/// # Errors
///
/// When this is not a worker.
pub fn board() -> std::result::Result<&'static Board, OsError> {
    let shared = shared(Shared::take).map_err(|e| OsError(e.to_string()))?;
    Ok(shared.board)
}

/// Opens the keyboard for the loop. Takes nothing.
///
/// # Errors
///
/// When this is not a worker, or macOS refuses a thread.
pub fn open() -> std::result::Result<MacOs<machine::Real>, OsError> {
    let board = board()?;
    let front = Arc::new(Front::default());
    let machine = machine::Real::open(&front)?;
    Ok(MacOs::new(machine, front, board))
}

/// Names and parents of programs, for the user to see who asks for something.
struct Programs;

impl Processes for Programs {
    fn file_of(&self, pid: i32) -> Option<String> {
        look::file_of(pid)
    }

    fn parent(&self, pid: i32) -> Option<i32> {
        look::parent(pid)
    }
}

struct Connection(UnixStream);

impl Stream for Connection {
    fn read(&self, into: &mut [u8]) -> Result<usize> {
        Stream::read(&self.0, into)
    }

    fn write(&self, bytes: &[u8]) -> Result<usize> {
        Stream::write(&self.0, bytes)
    }

    fn read_within(&self, limit: Option<Duration>) -> Result<()> {
        self.0.read_within(limit)
    }

    fn write_within(&self, limit: Duration) -> Result<()> {
        self.0.write_within(limit)
    }

    fn close(&self) {
        self.0.close();
    }

    fn program(&self) -> String {
        unix::program_of(&self.0, &Programs)
    }
}

struct Door(UnixListener);

impl Listener for Door {
    fn accept(&self) -> Result<Option<Arc<dyn Stream>>> {
        let stream = unix::accept(&self.0)?;
        Ok(stream.map(|stream| Arc::new(Connection(stream)) as Arc<dyn Stream>))
    }
}

impl Platform for Desktop {
    fn usual_socket(&self) -> Option<PathBuf> {
        None
    }

    fn listen(&self, at: &Path) -> std::result::Result<Box<dyn Listener>, String> {
        Ok(Box::new(Door(unix::open(at)?)))
    }

    fn connect(&self, at: &Path) -> Result<Arc<dyn Stream>> {
        Ok(Arc::new(Connection(unix::connect(at)?)))
    }

    fn when_asked_to_stop(&self, stop: Stop) -> Result<()> {
        Unix.when_asked_to_stop(stop)
    }

    fn beat(&self, freeze: Duration) -> Result<Box<dyn Beat>> {
        let board = shared(Shared::take)?.board;
        let pipe = Unix.beat(freeze)?;
        let freeze = Micros::try_from(freeze.as_micros()).unwrap_or(Micros::MAX);
        Ok(Box::new(Watched::new(pipe, || board.watch(), freeze)))
    }

    fn starting(&self, worker: &mut Command) {
        // Without it the worker says why it cannot work.
        if let Ok(shared) = shared(Shared::make) {
            shared.give(worker);
        }
    }

    fn ask_to_stop(&self, worker: &Child) {
        Unix.ask_to_stop(worker);
    }

    fn watching(&self) {
        if let Some(shared) = SHARED.get() {
            shared.board.watched();
        }
    }

    /// macOS removed the tap with the worker, but the keys that it had sent
    /// down stay down (safety layer 4), and borrowed keys stay borrowed.
    fn cleared(&self) {
        (self.give_back)();
        if let Some(shared) = SHARED.get() {
            let held = shared.board.held();
            if !held.is_empty() {
                release(shared.board, &held, self.send);
            }
        }
    }

    fn other_remappers(&self) -> Option<Vec<String>> {
        let programs = look::programs();
        Some(remappers::names(programs.iter().map(String::as_str)))
    }

    fn at_sign_in(&self, on: Option<bool>) -> std::result::Result<bool, String> {
        sign_in::at_sign_in(on)
    }

    fn end_at_once(&self) -> ! {
        Unix.end_at_once()
    }
}
