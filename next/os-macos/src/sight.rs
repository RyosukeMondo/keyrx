//! Whether keys are seen at all, and whether the person is there.
//!
//! macOS hides every key from other programs while a password is typed ("Secure
//! Input"), on the lock screen and for another user. Keys go up there without
//! anybody telling.

use keyrx_engine::Micros;
use keyrx_host::session::Presence;

/// What macOS says at one moment.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct View {
    /// The user allows keyrx to change keys.
    pub allowed: bool,
    /// The tap is there and switched on; true as long as none is wanted.
    pub tap_works: bool,
    /// A program asks for a password, or forgot to say that it is done.
    pub secure_input: bool,
    /// Its name.
    pub secure_by: Option<String>,
    pub locked: bool,
    /// Another user has the screen.
    pub away: bool,
    /// How long the computer has slept since it started, all together.
    pub slept: Micros,
    pub caps_lock: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            allowed: true,
            tap_works: true,
            secure_input: false,
            secure_by: None,
            locked: false,
            away: false,
            slept: 0,
            caps_lock: false,
        }
    }
}

/// The clocks are not read at the same moment.
const A_NAP: Micros = 500_000;

impl View {
    /// Whether keys are hidden from keyrx.
    #[must_use]
    pub const fn is_blind(&self) -> bool {
        !self.allowed || self.secure_input || self.locked || self.away
    }

    /// Whether releases may have been missed since `before`.
    #[must_use]
    pub const fn lost_sight_since(&self, before: &Self) -> bool {
        self.is_blind() != before.is_blind() || !self.tap_works || self.slept > before.slept + A_NAP
    }

    /// Recording is allowed only while the person is there.
    #[must_use]
    pub const fn presence(&self) -> Presence {
        if self.locked || self.away {
            Presence::Away
        } else {
            Presence::Present
        }
    }
}
