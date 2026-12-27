//! What is asked of Windows, so that everything else can be tested without it.

use keyrx_engine::Micros;
use keyrx_host::os::{OsError, Waker};

use crate::keys::Place;

/// A key to send down or up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Press {
    pub place: Place,
    pub down: bool,
}

/// What changes the keys of the number pad.
pub trait Pad {
    /// The Shift keys that are down for the programs.
    fn shifts(&self) -> Vec<Place>;

    /// Whether `NumLock` is on. This costs more than the other one.
    fn num_lock(&self) -> bool;
}

pub trait Machine {
    /// Microseconds on a clock that never goes back; the hook uses it, too.
    fn now(&self) -> Micros;

    /// Ends a running [`Machine::sleep`], from any thread.
    fn waker(&self) -> Waker;

    /// Until somebody wakes it or the time has come.
    fn sleep(&mut self, until: Option<Micros>);

    /// Sets the hook or takes it away. Both can be asked for twice.
    ///
    /// # Errors
    ///
    /// When Windows refuses.
    fn hook(&mut self, on: bool) -> Result<(), OsError>;

    /// Asks whether the window in front hides keys and takes none, and tells the
    /// front if that is news: Windows may not say it by itself.
    fn look_around(&mut self) -> bool;

    /// Sends in this order. Says how many Windows took: none of them while
    /// another desktop is there, such as the lock screen.
    fn send(&mut self, presses: &[Press]) -> usize;

    /// When somebody used keyboard or mouse last, on the clock of
    /// [`crate::keys::Raw::time`].
    fn used(&self) -> u32;

    /// Sends a key that nobody has, for the hook to hear. `false`: Windows
    /// does not take it now.
    fn ask_hook(&mut self) -> bool;

    /// The keys that Windows believes to be down.
    fn down(&self) -> Vec<Place>;

    /// Whether this is the only keyrx of the session. It stays so as long as
    /// the process lives.
    ///
    /// # Errors
    ///
    /// When Windows does not say.
    fn claim(&mut self) -> Result<bool, OsError>;
}
