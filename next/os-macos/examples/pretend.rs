//! The program `keyrx` with real processes on a pretend Mac, for
//! `tests/processes.rs`. No key of this computer is read or sent.
//!
//! The folder in `KEYRX_PRETEND` is the outside: what stands in `hands` is
//! pressed, `typed` is what programs got, and `watchdog` what the watchdog did.
#![allow(clippy::unwrap_used)]

#[cfg(target_os = "macos")]
mod pretend {
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use keyrx_engine::{Key, Micros};
    use keyrx_host::os::{Keyboard, OsError, Waker};
    use keyrx_os_macos::fake::Mac;
    use keyrx_os_macos::keys::Place;
    use keyrx_os_macos::machine::{Codes, Machine, Press};
    use keyrx_os_macos::macos::{self, process, Desktop};
    use keyrx_os_macos::os::MacOs;
    use keyrx_os_macos::roster::Plugged;
    use keyrx_os_macos::sight::View;

    const KEYBOARD: u64 = 7;
    const ROUND: Duration = Duration::from_millis(5);

    fn file(name: &str) -> PathBuf {
        PathBuf::from(std::env::var_os("KEYRX_PRETEND").unwrap()).join(name)
    }

    fn write(name: &str, text: &str) {
        let mut options = std::fs::OpenOptions::new();
        let mut file = options.create(true).append(true).open(file(name)).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    /// A pretend Mac whose time passes by itself.
    struct Live {
        mac: Mac,
        since: Instant,
    }

    impl Live {
        /// Types what `hands` says and writes down what arrives.
        fn round(&self) {
            let mac = &self.mac;
            let real = Micros::try_from(self.since.elapsed().as_micros()).unwrap();
            mac.pass(real.saturating_sub(Machine::now(mac)));
            let mut said = String::new();
            if let Ok(mut hands) = std::fs::File::open(file("hands")) {
                hands.read_to_string(&mut said).unwrap();
                std::fs::remove_file(file("hands")).unwrap();
            }
            for word in said.split_whitespace() {
                let (sign, name) = word.split_at(1);
                let place = Place::of_key(Key::from_name(name).unwrap()).unwrap();
                mac.key(KEYBOARD, place, sign == "+");
            }
            let typed = mac.text();
            if !typed.is_empty() {
                write("typed", &format!("{typed} "));
            }
        }
    }

    impl Machine for Live {
        fn now(&self) -> Micros {
            self.mac.now()
        }
        fn waker(&self) -> Waker {
            self.mac.waker()
        }
        fn sleep(&mut self, _: Option<Micros>) {
            std::thread::sleep(ROUND);
            self.round();
        }
        fn tap(&mut self, on: bool) -> Result<(), OsError> {
            self.mac.tap(on)
        }
        fn look(&mut self) -> View {
            self.mac.look()
        }
        fn keyboards(&mut self, codes: &Codes) -> Vec<Plugged> {
            self.mac.keyboards(codes)
        }
        fn send(&mut self, presses: &[Press]) {
            self.mac.send(presses);
            self.round();
        }
        fn switch_caps_lock(&mut self) -> bool {
            self.mac.switch_caps_lock()
        }
        fn down(&self) -> Vec<Place> {
            self.mac.down()
        }
        fn repeats(&self) -> (Micros, Micros) {
            (Micros::MAX, Micros::MAX)
        }
        fn claim(&mut self) -> Result<bool, OsError> {
            Ok(true)
        }
        fn unclaim(&mut self) {}
    }

    fn open() -> Result<MacOs<Live>, OsError> {
        let mac = Mac::default();
        mac.plug(KEYBOARD, "Pretend Keyboard", false);
        let front = Arc::clone(&mac.front);
        let since = Instant::now();
        Ok(MacOs::new(Live { mac, since }, front, process::board()?))
    }

    static PRETEND: Desktop = Desktop {
        send: |presses| {
            for press in presses {
                let name = press.place.key().and_then(Key::name).unwrap();
                let sign = if press.down { '+' } else { '-' };
                write("watchdog", &format!("{sign}{name} "));
            }
        },
        give_back: || write("watchdog", "back "),
    };

    pub fn main() -> std::process::ExitCode {
        use keyrx_host::cli;
        let none: fn() -> Result<Vec<Keyboard>, OsError> = || Ok(Vec::new());
        cli::main(&cli::System {
            open,
            list: none,
            prepare: macos::prepare,
            session: macos::look::watch_session,
            notices: keyrx_host::notice::nowhere,
            in_front: keyrx_host::in_front::Where::Nowhere("a pretend computer"),
            platform: &PRETEND,
        })
    }
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    pretend::main()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
