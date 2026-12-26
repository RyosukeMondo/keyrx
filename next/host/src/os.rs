//! What the host needs from an operating system.
//!
//! A backend finds keyboards, takes them away from the other programs, reads
//! them, sends keys, and gives them back. It decides nothing.
//!
//! Rules for every backend:
//!
//! - It never lists its own output, nor that of another keyrx, nor anything
//!   that is not a keyboard.
//! - When the process ends, however it ends, all keyboards are free again and
//!   no key it sent stays down.
//! - Auto-repeat of a named key is not reported.
//! - It never writes to a log which keys were pressed.

use std::fmt;
use std::sync::Arc;

use keyrx_engine::{Key, Micros};

use crate::last_look::LastLook;
use crate::protocol::Reason;

/// One keyboard while it is plugged in. An id is not used again.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct KeyboardId(pub u32);

/// A keyboard that could be taken.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Keyboard {
    pub id: KeyboardId,
    /// The name people see, and what `--device` asks for.
    pub name: String,
    /// All it is known by, for the patterns of a profile: the name, a serial
    /// number, where it is plugged in.
    pub names: Vec<String>,
}

/// Something a keyboard says, or something to say to the computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Signal {
    Key {
        key: Key,
        press: bool,
    },
    /// A key without a name in keyrx, by its number on this system. It is
    /// passed on as it is.
    Unnamed {
        code: u32,
        state: State,
    },
    /// A keyboard with a pointer or wheel moved it.
    Motion {
        axis: u16,
        by: i32,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Down,
    Up,
    Repeat,
}

/// What [`Os::wait`] reports.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// A taken keyboard said something. `at` is when it happened, by the
    /// clock of [`Os::now`], not when it was read.
    Input {
        at: Micros,
        keyboard: KeyboardId,
        signal: Signal,
    },
    /// [`Os::keyboards`] may have a new answer.
    KeyboardsChanged,
    /// A taken keyboard is gone. It needs no [`Os::let_go`].
    Unplugged { at: Micros, keyboard: KeyboardId },
    /// All keys of a keyboard that answered [`Taken::KeysDown`] are up:
    /// [`Os::take`] can be tried again.
    Ready(KeyboardId),
}

/// The answer to [`Os::take`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Taken {
    Yes,
    /// Not taken: a key is down, and the other programs would never see it
    /// released. The backend watches and reports [`Event::Ready`].
    KeysDown,
}

/// Why the system refused, in words for the user.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OsError(pub String);

impl fmt::Display for OsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OsError {}

impl From<OsError> for Reason {
    fn from(OsError(detail): OsError) -> Self {
        Self::Other { detail }
    }
}

/// Ends a running [`Os::wait`] early, from any thread.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// An operating system.
pub trait Os {
    /// Microseconds on a clock that never goes back.
    fn now(&self) -> Micros;

    fn waker(&self) -> Waker;

    /// The keyboards that are plugged in, taken or not. Finding out must not
    /// open or change them.
    ///
    /// # Errors
    ///
    /// When the system cannot say.
    fn keyboards(&mut self) -> Result<Vec<Keyboard>, OsError>;

    /// Makes sure that no other keyrx uses this keyboard as long as this
    /// process lives, also while it is given back (the other one would take it
    /// in the moment the emergency keys free it) and while it is pulled out and
    /// plugged in again. `false`: another one does.
    ///
    /// # Errors
    ///
    /// When it is not allowed to ask.
    fn claim(&mut self, keyboard: KeyboardId) -> Result<bool, Reason>;

    /// Takes a keyboard away from all other programs. A key the others saw go
    /// down must have gone up before that.
    ///
    /// # Errors
    ///
    /// When it is not allowed, or another program holds it.
    fn take(&mut self, keyboard: KeyboardId) -> Result<Taken, Reason>;

    /// Gives it back, or stops waiting for its keys to go up. Unknown ids are
    /// ignored.
    ///
    /// Returns what was typed on it before that moment and not reported yet,
    /// with the times: no other program got it, so it would be lost.
    fn let_go(&mut self, keyboard: KeyboardId) -> Vec<(Micros, Signal)>;

    /// Everything that was typed on the keyboards before [`Os::let_go`] is sent
    /// now, and all that was held is released. A system that goes on to stop
    /// keys until then, so that none overtakes the others, ends that here.
    fn is_given_back(&mut self) {}

    /// Sleeps until something happens, the time is `until`, or it is woken,
    /// and adds what happened to `events`, ordered by time.
    ///
    /// Returns a time up to which everything that happened has been reported.
    /// The host decides "held long enough" by that time, so a key released
    /// just before a limit counts as released even if the host woke up late.
    ///
    /// # Errors
    ///
    /// Only when no keyboard can be read any more; the host then stops.
    fn wait(&mut self, until: Option<Micros>, events: &mut Vec<Event>) -> Result<Micros, OsError>;

    /// Sends to the computer, in this order.
    ///
    /// # Errors
    ///
    /// When nothing can be sent any more; the host then stops.
    fn send(&mut self, signals: &[Signal]) -> Result<(), OsError>;

    /// A second reader of the taken keyboards, for when the first one hangs.
    /// `None`: this system has none, and what is pressed then is forgotten.
    fn last_look(&self) -> Option<Box<dyn LastLook>> {
        None
    }

    /// Why rules for the keyboards that fit `pattern` cannot apply now. `None`:
    /// they can, or no such keyboard is there.
    /// Asked again after [`Event::KeyboardsChanged`].
    fn why_off(&self, _pattern: &str) -> Option<Reason> {
        None
    }

    /// Keys that change others, that nobody holds and that the system does not
    /// let keyrx release now. Pressing and releasing the real key helps.
    fn stuck(&self) -> Vec<Key> {
        Vec::new()
    }

    /// The program for which the system hides all keys from keyrx now, so that
    /// they type as they are printed. Empty: nobody knows which. `notes` says
    /// it, too.
    fn hidden_by(&self) -> Option<String> {
        None
    }

    /// What the user should know at this moment.
    fn notes(&self) -> Vec<Reason> {
        Vec::new()
    }
}
