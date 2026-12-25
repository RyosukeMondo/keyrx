//! What is asked of macOS, so that everything else can be tested without it.

use keyrx_engine::Micros;
use keyrx_host::os::{OsError, Waker};

use crate::keys::Place;
use crate::roster::Plugged;
use crate::sight::View;

/// A key to send down or up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Press {
    pub place: Place,
    pub down: bool,
    /// The key is down already and is repeated.
    pub again: bool,
    /// The modifiers that are down with it, by their bits.
    pub flags: u64,
    /// Of the keyboard whose key it was, see [`crate::events::Raw::layout`].
    pub layout: i64,
}

pub trait Machine {
    /// Microseconds on a clock that never goes back; the tap uses it, too.
    fn now(&self) -> Micros;

    /// Ends a running [`Machine::sleep`], from any thread.
    fn waker(&self) -> Waker;

    /// Until somebody wakes it or the time has come.
    fn sleep(&mut self, until: Option<Micros>);

    /// Sets the tap or takes it away. Both can be asked for twice; a tap that
    /// was switched off is switched on.
    ///
    /// # Errors
    ///
    /// When the user has not allowed it.
    fn tap(&mut self, on: bool) -> Result<(), OsError>;

    fn look(&mut self) -> View;

    /// The keyboards that are plugged in. `borrow`: with other codes for the
    /// keys that macOS does not tell properly; else they get their own back.
    fn keyboards(&mut self, borrow: bool) -> Vec<Plugged>;

    /// Sends in this order. macOS does not say whether it took them.
    fn send(&mut self, presses: &[Press]);

    /// Switches the lamp of `CapsLock` and what it means. Returns whether it is
    /// on now.
    fn switch_caps_lock(&mut self) -> bool;

    /// The keys that are down on the keyboards.
    fn down(&self) -> Vec<Place>;

    /// How long a key is held until it repeats, and the time between two.
    fn repeats(&self) -> (Micros, Micros);

    /// Whether this is the only keyrx of the user. It stays so as long as the
    /// process lives.
    ///
    /// # Errors
    ///
    /// When macOS does not say.
    fn claim(&mut self) -> Result<bool, OsError>;
}
