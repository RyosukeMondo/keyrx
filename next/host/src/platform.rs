//! What the program around the loop needs from a system: two processes that
//! watch each other, and a line to the other programs of the user.
//!
//! [`crate::Os`] is about keys; this is about everything else. The host has the
//! part for Unix ([`crate::unix`]) itself; `keyrx-os-windows` brings the other.

use std::io::{Read, Result, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::Duration;

use crate::beat::Beat;

/// Called when somebody outside asks this process to stop.
pub type Stop = Box<dyn Fn() + Send + Sync>;

/// One connection, for one thread that reads and one that writes.
pub trait Stream: Send + Sync {
    /// 0: the other side has closed it. Longer than the limit: an error of the
    /// kind `TimedOut` or `WouldBlock`.
    ///
    /// # Errors
    ///
    /// When the connection is broken.
    fn read(&self, into: &mut [u8]) -> Result<usize>;

    /// # Errors
    ///
    /// When the connection is broken, or nobody reads for too long.
    fn write(&self, bytes: &[u8]) -> Result<usize>;

    /// How long one read may take; `None`: for ever.
    ///
    /// # Errors
    ///
    /// When the system refuses.
    fn read_within(&self, limit: Option<Duration>) -> Result<()>;

    /// How long one write may take.
    ///
    /// # Errors
    ///
    /// When the system refuses.
    fn write_within(&self, limit: Duration) -> Result<()>;

    /// Ends it for both sides, whoever is reading or writing.
    fn close(&self);

    /// The program at the other end, for the eyes of the user: its file and its
    /// process id.
    fn program(&self) -> String {
        "(unknown)".into()
    }
}

/// Where other programs connect.
pub trait Listener: Send {
    /// Waits for the next program. `None`: it was not one of this user.
    ///
    /// # Errors
    ///
    /// When there is no connection now; it can be tried again.
    fn accept(&self) -> Result<Option<Arc<dyn Stream>>>;
}

impl Listener for Box<dyn Listener> {
    fn accept(&self) -> Result<Option<Arc<dyn Stream>>> {
        (**self).accept()
    }
}

/// A connection as the standard library likes it.
pub struct Line(pub Arc<dyn Stream>);

impl Read for Line {
    fn read(&mut self, into: &mut [u8]) -> Result<usize> {
        self.0.read(into)
    }
}

impl Write for Line {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

pub trait Platform: Sync {
    /// Where the service listens if nobody says it. `None`: the usual place of
    /// a Unix ([`crate::options::Folders::socket`]).
    fn usual_socket(&self) -> Option<PathBuf>;

    /// Where the service of this user listens if it was installed for the whole
    /// computer and says so itself. The commands look there first.
    fn installed_socket(&self) -> Option<PathBuf> {
        None
    }

    /// Opens the place where programs of this user connect, and nobody else.
    ///
    /// # Errors
    ///
    /// When another service has it, or it cannot be made.
    fn listen(&self, at: &Path) -> std::result::Result<Box<dyn Listener>, String>;

    /// # Errors
    ///
    /// When no service listens there.
    fn connect(&self, at: &Path) -> Result<Arc<dyn Stream>>;

    /// From now on calls `stop` when this process is asked to end.
    ///
    /// # Errors
    ///
    /// When it could not be heard.
    fn when_asked_to_stop(&self, stop: Stop) -> Result<()>;

    /// The worker's side of the pipe to the watchdog, which is its standard
    /// output.
    ///
    /// # Errors
    ///
    /// When there is no watchdog.
    fn beat(&self, freeze: Duration) -> Result<Box<dyn Beat>>;

    /// Before the watchdog starts a worker.
    fn starting(&self, worker: &mut Command);

    /// Asks a worker to end in order.
    fn ask_to_stop(&self, worker: &Child);

    /// The watchdog heard a sign of life. Whoever watches the watchdog can be
    /// told now that it runs, too.
    fn watching(&self);

    /// The worker is gone, however it ended. What the system does not clean up
    /// is done here.
    fn cleared(&self);

    /// Asked by the watchdog when a worker crashed or froze: whether another
    /// program held it up. Such an end does not count as a crash.
    fn held_up_by_another(&self) -> bool {
        false
    }

    /// The programs that change keys, too, and run now, by the names people
    /// know. `None`: the system sees to it that they do not disturb each other,
    /// as Linux does, where a keyboard is taken by one of them.
    fn other_remappers(&self) -> Option<Vec<String>> {
        None
    }

    /// Whether the service starts when the user signs in; with `on` it changes
    /// that.
    ///
    /// # Errors
    ///
    /// When the system refuses, or has another way for it.
    fn at_sign_in(&self, on: Option<bool>) -> std::result::Result<bool, String>;

    /// Ends this process at once and lets it count as a crash.
    fn end_at_once(&self) -> !;
}
