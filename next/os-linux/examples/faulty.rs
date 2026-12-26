//! The program `keyrx` with a fault built in, for the tests of the watchdog:
//! the part that handles keys hangs for ever when it should send F24, and ends
//! at once when it should send F23. After F22 giving a keyboard back takes a
//! second. All else, such as the control socket, stays alive.
#![forbid(unsafe_code)]

use std::process::ExitCode;

use keyrx_engine::{Key, Micros};
use keyrx_host::cli::{self, System};
use keyrx_host::in_front::Where;
use keyrx_host::last_look::LastLook;
use keyrx_host::os::{Event, Keyboard, KeyboardId, Os, OsError, Signal, Taken, Waker};
use keyrx_host::protocol::Reason;
use keyrx_os_linux::{keyboards, open_eye, prepare, show_notices, watch_session, Linux};

struct Faulty(Linux, bool);

impl Os for Faulty {
    fn now(&self) -> Micros {
        self.0.now()
    }
    fn waker(&self) -> Waker {
        self.0.waker()
    }
    fn keyboards(&mut self) -> Result<Vec<Keyboard>, OsError> {
        self.0.keyboards()
    }
    fn claim(&mut self, keyboard: KeyboardId) -> Result<bool, Reason> {
        self.0.claim(keyboard)
    }
    fn take(&mut self, keyboard: KeyboardId) -> Result<Taken, Reason> {
        self.0.take(keyboard)
    }
    fn let_go(&mut self, keyboard: KeyboardId) -> Vec<(Micros, Signal)> {
        if self.1 {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        self.0.let_go(keyboard)
    }
    fn wait(&mut self, until: Option<Micros>, events: &mut Vec<Event>) -> Result<Micros, OsError> {
        self.0.wait(until, events)
    }
    fn last_look(&self) -> Option<Box<dyn LastLook>> {
        self.0.last_look()
    }
    fn send(&mut self, signals: &[Signal]) -> Result<(), OsError> {
        let sends = |name| {
            let key = Key::from_name(name);
            let mut signals = signals.iter();
            signals.any(|s| matches!(s, Signal::Key { key: k, press: true } if Some(*k) == key))
        };
        if sends("F24") {
            loop {
                std::hint::spin_loop();
            }
        }
        if sends("F23") {
            std::process::abort();
        }
        self.1 |= sends("F22");
        self.0.send(signals)
    }
}

fn main() -> ExitCode {
    cli::main(&System {
        open: || Linux::open().map(|linux| Faulty(linux, false)),
        list: keyboards,
        prepare,
        session: watch_session,
        notices: show_notices,
        in_front: Where::Apart(open_eye),
        platform: &keyrx_host::unix::Unix,
    })
}
