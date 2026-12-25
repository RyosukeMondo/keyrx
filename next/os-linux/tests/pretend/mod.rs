//! Pretend keyboards, and eyes on what the computer gets.
//!
//! Only devices made here are used, found by a name nobody else has. They
//! cannot press keys that would do something to the computer the tests run on.
#![allow(dead_code)]

pub mod service;
pub mod typing;

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use evdev::raw_stream::RawDevice;
use evdev::uinput::{VirtualDevice, VirtualDeviceBuilder};
use evdev::{AttributeSet, EventType, InputEvent, InputEventKind, Key as Code, RelativeAxisType};
use keyrx_engine::{Key, KEY_NAMES};
use keyrx_host::fake::Limit;
use keyrx_os_linux::{code_of, key_of};
use nix::fcntl::{fcntl, FcntlArg, OFlag};
use std::os::fd::AsRawFd;

/// A key without a name in keyrx (`KEY_PROG1`).
pub const UNNAMED: u16 = 148;

/// Nothing may take longer than this, except what is told otherwise.
pub const LIMIT: Duration = Duration::from_secs(5);

/// The computer would switch off, or the kernel would do something.
pub const DANGEROUS: [&str; 4] = ["Power", "Sleep", "Wake", "PrintScreen"];

pub fn key(name: &str) -> Key {
    Key::from_name(name).unwrap_or_else(|| panic!("no key {name}"))
}

/// A name nobody else has.
pub fn unique(tag: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    // In each container the processes count from 1, and all see all devices.
    let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    let now = now.as_micros() % 1_000_000_000;
    format!("kx-{}-{now}-{next}-{tag}", std::process::id())
}

#[track_caller]
pub fn wait_until(what: &str, mut done: impl FnMut() -> bool) -> Duration {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < LIMIT, "waited too long for: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
    start.elapsed()
}

pub fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// The newest device called exactly `name`.
pub fn node(name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir("/sys/class/input").unwrap();
    let nodes = entries.filter_map(|entry| {
        let entry = entry.unwrap();
        let node = entry.file_name().into_string().unwrap();
        let number: u32 = node.strip_prefix("event")?.parse().ok()?;
        let its = std::fs::read_to_string(entry.path().join("device/name")).ok()?;
        (its.trim_end() == name).then_some(number)
    });
    let path = PathBuf::from(format!("/dev/input/event{}", nodes.max()?));
    path.exists().then_some(path)
}

/// A keyboard that a test types on.
pub struct Pretend {
    pub name: String,
    device: VirtualDevice,
    _limit: Limit,
}

impl Pretend {
    pub fn new(tag: &str) -> Self {
        Self::named(&unique(tag))
    }

    pub fn named(name: &str) -> Self {
        let safe = KEY_NAMES.iter().filter(|(_, n)| !DANGEROUS.contains(n));
        let codes = safe.map(|&(id, _)| code_of(Key(id)).unwrap());
        let keys: AttributeSet<Code> = codes.chain([UNNAMED]).map(Code::new).collect();
        Self::with_keys(name, &keys)
    }

    /// Something with keys that is not a keyboard.
    pub fn remote(name: &str) -> Self {
        let keys = AttributeSet::from_iter([Code::new(UNNAMED), Code::KEY_A]);
        Self::with_keys(name, &keys)
    }

    fn with_keys(name: &str, keys: &AttributeSet<Code>) -> Self {
        let axes = AttributeSet::from_iter([RelativeAxisType::REL_WHEEL]);
        let build = || {
            VirtualDeviceBuilder::new()?
                .name(name)
                .with_keys(keys)?
                .with_relative_axes(&axes)?
                .build()
        };
        let device = build().expect("a uinput device: run scripts/uinput-tests.sh");
        wait_until("the node of a pretend keyboard", || node(name).is_some());
        let name = name.to_owned();
        let _limit = Limit::new();
        Self {
            name,
            device,
            _limit,
        }
    }

    pub fn raw(&mut self, code: u16, value: i32) {
        let event = InputEvent::new(EventType::KEY, code, value);
        self.device.emit(&[event]).unwrap();
    }

    pub fn wheel(&mut self, by: i32) {
        let axis = RelativeAxisType::REL_WHEEL.0;
        let event = InputEvent::new(EventType::RELATIVE, axis, by);
        self.device.emit(&[event]).unwrap();
    }

    pub fn key(&mut self, name: &str, press: bool) {
        self.raw(code_of(key(name)).unwrap(), i32::from(press));
    }

    pub fn down(&mut self, name: &str) {
        self.key(name, true);
    }

    pub fn up(&mut self, name: &str) {
        self.key(name, false);
    }

    pub fn tap(&mut self, name: &str) {
        self.down(name);
        self.up(name);
    }
}

/// Opens the device called `name`. Reading does not wait.
pub fn reader(name: &str) -> RawDevice {
    let device = RawDevice::open(node(name).unwrap()).unwrap();
    let fd = device.as_raw_fd();
    let flags = OFlag::from_bits_retain(fcntl(fd, FcntlArg::F_GETFL).unwrap());
    fcntl(fd, FcntlArg::F_SETFL(flags | OFlag::O_NONBLOCK)).unwrap();
    device
}

/// A key event: when it was stamped, its code and value.
pub type Seen = (std::time::SystemTime, u16, i32);

/// Like `+A`.
pub fn word(&(_, code, value): &Seen) -> String {
    let sign = ["-", "+", "="][usize::try_from(value).unwrap()];
    match key_of(code) {
        Some(key) => format!("{sign}{}", key.name().unwrap()),
        None => format!("{sign}{code}"),
    }
}

/// What another program sees of a device. A thread reads all the time, as a
/// desktop does.
pub struct Eyes {
    news: Receiver<Seen>,
    reader: Option<JoinHandle<()>>,
    close: Arc<AtomicBool>,
    seen: Vec<Seen>,
}

impl Eyes {
    /// Opens the device called `name`. `alone`: what it says goes nowhere
    /// else, so that it does nothing to the computer the test runs on.
    pub fn on(name: &str, alone: bool) -> Self {
        wait_until("a device to look at", || node(name).is_some());
        Self::with(reader(name), alone)
    }

    fn with(mut device: RawDevice, alone: bool) -> Self {
        if alone {
            device.grab().unwrap();
        }
        let (tell, news) = channel();
        let close = Arc::new(AtomicBool::new(false));
        let closed = Arc::clone(&close);
        let reader = std::thread::spawn(move || read(device, &tell, &closed));
        Self {
            news,
            reader: Some(reader),
            close,
            seen: Vec::new(),
        }
    }

    /// All key events since [`Eyes::typed`].
    pub fn look(&mut self) -> &[Seen] {
        self.seen.extend(self.news.try_iter());
        &self.seen
    }

    pub fn wait_until_gone(&mut self) {
        let reader = self.reader.as_ref().unwrap();
        wait_until("the device to go", || reader.is_finished());
    }

    /// What was seen since the last call, like `+A -A`.
    pub fn typed(&mut self) -> String {
        self.look();
        let words: Vec<_> = self.seen.drain(..).map(|seen| word(&seen)).collect();
        words.join(" ")
    }

    /// Waits until exactly this was typed.
    pub fn expect(&mut self, expected: &str) {
        let words = expected.split_whitespace().count();
        let start = Instant::now();
        while self.look().len() < words && start.elapsed() < LIMIT {
            std::thread::sleep(Duration::from_micros(200));
        }
        // And nothing more.
        pause(20);
        assert_eq!(self.typed(), expected);
    }
}

impl Drop for Eyes {
    fn drop(&mut self) {
        self.close.store(true, Ordering::Relaxed);
        let _ = self.reader.take().unwrap().join();
    }
}

/// Ends when the device is gone.
fn read(mut device: RawDevice, tell: &Sender<Seen>, close: &AtomicBool) {
    while !close.load(Ordering::Relaxed) {
        match device.fetch_events() {
            Ok(events) => {
                for event in events {
                    match event.kind() {
                        InputEventKind::Key(key) => {
                            let _ = tell.send((event.timestamp(), key.code(), event.value()));
                        }
                        InputEventKind::Synchronization(s) if s.0 == 3 => {
                            // Not `eprintln`: a test keeps that to itself.
                            let words = b"the test was too slow and missed events\n";
                            let _ = std::io::stderr().write_all(words);
                            std::process::abort();
                        }
                        _ => {}
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_micros(100));
            }
            Err(_) => return,
        }
    }
}
