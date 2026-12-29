//! Which program is in front, for the rules that ask for one.
//!
//! A system brings an [`Eye`] and says with [`Where`] in which process it
//! looks. On Linux that is `keyrx apps`, a program of the desktop session; the
//! service itself cannot see the desktop. Where the service is a program of the
//! user already, a thread of it looks. Either way there is one source at a time.
//!
//! The eye can also see whether the input method is on, as Windows tells it for
//! the program in front.
//!
//! Only the name of the program's class leaves an eye, never the title of a
//! window, and it is written nowhere.

use std::io::Result;
use std::time::Duration;

pub use keyrx_journal::InputMethod;

use crate::orders::{Desk, InFront, Order, Owner};
use crate::protocol::Reason;

/// How long one look waits for a change. What was seen is said again after
/// each look.
pub const AGAIN: Duration = Duration::from_secs(3);

/// The source inside the service. Connections count from 1.
const INSIDE: Owner = 0;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Seen {
    /// The name of its class, as the desktop writes it.
    Program(String),
    /// No window has the keyboard.
    Nothing,
    /// The desktop does not tell now, or never. Why, for the user.
    Unknown(Reason),
}

pub trait Eye {
    /// Waits for a change, at most this long, and says what is in front then.
    ///
    /// Each time the desktop has to have answered: what was seen earlier may
    /// not be said again when the desktop hangs.
    ///
    /// # Errors
    ///
    /// When the desktop is gone.
    fn look(&mut self, within: Duration) -> Result<Seen>;

    /// The input method of the program that the last look saw. `None`: this
    /// desktop does not tell. A change of it ends a look, too.
    fn input_method(&mut self) -> Option<InputMethod> {
        None
    }
}

/// What an eye may do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct May {
    /// Use the protocol of KDE, which is meant for its own programs only.
    pub ask_kde: bool,
}

/// Finds the desktop. After [`Reason::DesktopSilent`] it is worth another try:
/// while a session starts, the desktop can take longer than the patience of an
/// eye.
pub type Open = fn(May) -> std::result::Result<Box<dyn Eye>, Reason>;

/// Where the eye is.
#[derive(Clone, Copy)]
pub enum Where {
    /// In a process of its own, `keyrx apps`.
    Apart(Open),
    /// On a thread of the service.
    Inside(Open),
    /// Not built for this system; why, for the user.
    Nowhere(&'static str),
}

impl Where {
    /// Why nothing is known before anybody said something.
    #[must_use]
    pub fn before(self) -> Reason {
        match self {
            Self::Apart(_) => Reason::AppsNotRunning,
            Self::Inside(_) => Reason::NotAskedYet,
            Self::Nowhere(why) => Reason::other(why),
        }
    }
}

impl From<Seen> for InFront {
    fn from(seen: Seen) -> Self {
        let (names, because) = match seen {
            Seen::Program(name) => (vec![name], None),
            Seen::Nothing => (Vec::new(), None),
            Seen::Unknown(why) => (Vec::new(), Some(why)),
        };
        Self { names, because }
    }
}

/// Looks until `say` returns `false`.
///
/// # Errors
///
/// When the desktop is gone.
pub fn watch(eye: &mut dyn Eye, mut say: impl FnMut(Seen) -> bool) -> Result<()> {
    while say(eye.look(AGAIN)?) {}
    Ok(())
}

/// The same, and says each change of the input method.
fn watch_both(eye: &mut dyn Eye, desk: &Desk, say: &impl Fn(Seen) -> bool) -> Result<()> {
    let mut known = None;
    loop {
        let seen = eye.look(AGAIN)?;
        let new = eye.input_method();
        if new != known {
            if let Some(new) = new.clone() {
                desk.give(Order::InputMethod(new));
            }
            known = new;
        }
        if !say(seen) {
            return Ok(());
        }
    }
}

/// Looks on a thread of the service for as long as it runs.
pub(crate) fn watch_inside(open: Open, desk: Desk) -> Result<()> {
    std::thread::Builder::new().spawn(move || {
        let say = |seen: Seen| {
            // Nobody else can have taken the place for long: see the lease.
            let (reply, _) = std::sync::mpsc::channel();
            desk.give(Order::App {
                now: seen.into(),
                owner: INSIDE,
                program: "keyrx".into(),
                reply,
            })
        };
        loop {
            let why = match open(May { ask_kde: true }) {
                Ok(mut eye) => match watch_both(&mut *eye, &desk, &say) {
                    Ok(()) => return,
                    Err(e) => Reason::other(e.to_string()),
                },
                Err(why) => why,
            };
            if !say(Seen::Unknown(why)) {
                return;
            }
            std::thread::sleep(AGAIN);
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use std::sync::Arc;

    /// Sees one program, then the desktop is gone.
    struct Once(bool);

    impl Eye for Once {
        fn look(&mut self, _: Duration) -> Result<Seen> {
            if std::mem::replace(&mut self.0, true) {
                return Err(std::io::Error::other("no desktop"));
            }
            Ok(Seen::Program("game".into()))
        }
    }

    #[test]
    fn a_thread_of_the_service_is_a_source_like_any_other() {
        let (desk, orders) = Desk::new(Arc::new(|| {}));
        watch_inside(|_| Ok(Box::new(Once(false))), desk).unwrap();
        let next = || match orders.recv_timeout(Duration::from_secs(10)) {
            Ok(Order::App {
                now: InFront { names, because },
                owner: INSIDE,
                ..
            }) => (names, because),
            _ => panic!("nothing was said"),
        };
        assert_eq!(next(), (vec!["game".to_owned()], None));
        assert_eq!(next(), (Vec::new(), Some(Reason::other("no desktop"))));
        // It tries again, also after a while.
        assert_eq!(next().0, ["game"]);
    }

    /// The input method is on in the second look and stays so in the third.
    struct Switched(u32);

    impl Eye for Switched {
        fn look(&mut self, _: Duration) -> Result<Seen> {
            self.0 += 1;
            Ok(Seen::Nothing)
        }

        fn input_method(&mut self) -> Option<InputMethod> {
            let language = "ja".to_owned();
            Some(InputMethod {
                on: self.0 > 1,
                language,
            })
        }
    }

    #[test]
    fn a_change_of_the_input_method_is_said_once() {
        let (desk, orders) = Desk::new(Arc::new(|| {}));
        let left = std::cell::Cell::new(3);
        let say = |_| left.replace(left.get() - 1) > 1;
        watch_both(&mut Switched(0), &desk, &say).unwrap();
        let said = orders.try_iter().map(|order| match order {
            Order::InputMethod(input) => input.on,
            _ => panic!("something else"),
        });
        assert_eq!(said.collect::<Vec<_>>(), [false, true]);
    }
}
