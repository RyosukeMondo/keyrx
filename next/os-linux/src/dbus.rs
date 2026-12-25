//! As much of D-Bus as asking logind needs: calls with texts, answers and
//! signals. See <https://dbus.freedesktop.org/doc/dbus-specification.html>.
//!
//! A library for all of it would bring dozens of crates into the process that
//! sees every key.

mod wire;

use std::collections::VecDeque;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::time::Duration;

use wire::{length, parsed, written, ANSWER, SIGNAL};
pub use wire::{Call, Message, Value};

/// How long an answer may take.
const PATIENCE: Duration = Duration::from_secs(5);
/// Longer than anything logind says; the bus itself allows 128 MB.
const LONGEST: usize = 1 << 20;
const BUS: Call = Call {
    to: "org.freedesktop.DBus",
    path: "/org/freedesktop/DBus",
    interface: "org.freedesktop.DBus",
    member: "",
};

pub struct Bus {
    stream: UnixStream,
    serial: u32,
    signals: VecDeque<Message>,
}

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what.to_owned())
}

fn connect(address: &str) -> Result<UnixStream> {
    for one in address.split(';') {
        let Some(options) = one.strip_prefix("unix:") else {
            continue;
        };
        for option in options.split(',') {
            if let Some(path) = option.strip_prefix("path=") {
                return UnixStream::connect(path);
            }
            if let Some(name) = option.strip_prefix("abstract=") {
                return UnixStream::connect_addr(&SocketAddr::from_abstract_name(name)?);
            }
        }
    }
    Err(bad("no address that can be used"))
}

impl Bus {
    /// Connects and says hello.
    pub fn open(address: &str) -> Result<Self> {
        let mut stream = connect(address)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        let uid = nix::unistd::geteuid().to_string();
        let hex: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
        write!(stream, "\0AUTH EXTERNAL {hex}\r\n")?;
        let mut line = Vec::new();
        while !line.ends_with(b"\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte)?;
            line.extend(byte);
            if line.len() > 1000 {
                return Err(bad("a strange greeting"));
            }
        }
        if !line.starts_with(b"OK ") {
            return Err(Error::from(ErrorKind::PermissionDenied));
        }
        stream.write_all(b"BEGIN\r\n")?;
        let mut bus = Self {
            stream,
            serial: 0,
            signals: VecDeque::new(),
        };
        let member = "Hello";
        bus.call(Call { member, ..BUS }, &[])?;
        Ok(bus)
    }

    /// Asks for the signals that fit `rule`.
    pub fn listen(&mut self, rule: &str) -> Result<()> {
        let member = "AddMatch";
        self.call(Call { member, ..BUS }, &[rule]).map(drop)
    }

    /// Calls with texts and waits for the answer.
    pub fn call(&mut self, call: Call, arguments: &[&str]) -> Result<Vec<Value>> {
        self.serial += 1;
        let serial = self.serial;
        self.stream.write_all(&written(serial, call, arguments))?;
        loop {
            let message = self.read()?;
            if message.answers == Some(serial) {
                return match message.kind {
                    ANSWER => Ok(message.body),
                    _ => Err(Error::other("the call failed")),
                };
            }
            self.keep(message);
        }
    }

    fn keep(&mut self, message: Message) {
        if message.kind == SIGNAL {
            self.signals.push_back(message);
        }
    }

    /// The next signal, however long that takes.
    pub fn signal(&mut self) -> Result<Message> {
        loop {
            if let Some(signal) = self.signals.pop_front() {
                return Ok(signal);
            }
            // The begin of a message may take for ever, but not its rest.
            self.stream.set_read_timeout(None)?;
            let mut first = [0];
            self.stream.read_exact(&mut first)?;
            self.stream.set_read_timeout(Some(PATIENCE))?;
            let message = self.read_after(first)?;
            self.keep(message);
        }
    }

    fn read(&mut self) -> Result<Message> {
        let mut first = [0];
        self.stream.read_exact(&mut first)?;
        self.read_after(first)
    }

    fn read_after(&mut self, first: [u8; 1]) -> Result<Message> {
        let mut all = first.to_vec();
        all.resize(16, 0);
        self.stream
            .read_exact(all.get_mut(1..).unwrap_or_default())?;
        let length = length(&all).ok_or_else(|| bad("a strange message"))?;
        if length > LONGEST {
            return Err(bad("a message that is too long"));
        }
        all.resize(length, 0);
        self.stream
            .read_exact(all.get_mut(16..).unwrap_or_default())?;
        parsed(&all).ok_or_else(|| bad("a strange message"))
    }
}
