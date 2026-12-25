//! As much of D-Bus as keyrx needs: calls, answers, and the signals of one
//! service. See <https://dbus.freedesktop.org/doc/dbus-specification.html>.
//!
//! Every program on the bus can send messages here, as many and as long ones as
//! the bus allows. So only the bus itself and the one service that is followed
//! are listened to, known by names that the bus writes into each message; no
//! signal is kept, only that there was one; and a long message is thrown away
//! while it is read.
//!
//! A library for all of it would bring dozens of crates into the process that
//! sees every key.

mod wire;

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::time::{Duration, Instant};

use wire::{head, length, written, ANSWER, ERROR, SIGNAL};
pub use wire::{Argument, Call, Message, Value};

/// How long an answer may take.
const PATIENCE: Duration = Duration::from_secs(5);
/// Longer than anything logind says to a question of keyrx: 500 sessions take
/// 40 kB.
const LONGEST: usize = 1 << 16;
/// Said by the bus when another connection has a name.
const CHANGED: &str = "NameOwnerChanged";
const BUS: Call = Call {
    to: "org.freedesktop.DBus",
    path: "/org/freedesktop/DBus",
    interface: "org.freedesktop.DBus",
    member: "",
};

/// What the followed service said since the last question.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Heard {
    pub something: bool,
    /// Something that cannot wait for the answer to a question.
    pub urgent: bool,
}

pub struct Bus {
    stream: UnixStream,
    serial: u32,
    /// The name of the followed service, and the connection that has it now.
    service: String,
    owner: String,
    is_urgent: fn(&Message) -> bool,
    heard: Heard,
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
            service: String::new(),
            owner: String::new(),
            is_urgent: |_| false,
            heard: Heard::default(),
        };
        let member = "Hello";
        bus.call(Call { member, ..BUS }, &[])?;
        Ok(bus)
    }

    /// Listens to the signals of `service` from now on, whoever has that name.
    pub fn follow(&mut self, service: &str, is_urgent: fn(&Message) -> bool) -> Result<()> {
        self.is_urgent = is_urgent;
        let bus = BUS.to;
        let member = "AddMatch";
        for rule in [
            format!("type='signal',sender='{service}'"),
            format!("type='signal',sender='{bus}',member='{CHANGED}',arg0='{service}'"),
        ] {
            self.call(Call { member, ..BUS }, &[Argument::Text(&rule)])?;
        }
        self.meet(service)
    }

    /// From now on `service` can be called.
    pub fn meet(&mut self, service: &str) -> Result<()> {
        service.clone_into(&mut self.service);
        // One that is only started when somebody needs it.
        let member = "StartServiceByName";
        let start = [Argument::Text(service), Argument::Number(0)];
        let started = self.call(Call { member, ..BUS }, &start);
        let member = "GetNameOwner";
        let owner = self.call(Call { member, ..BUS }, &[Argument::Text(service)]);
        let owner = owner.or_else(|e| started.and(Err(e)))?;
        let owner = owner.first().and_then(Value::text);
        owner.unwrap_or_default().clone_into(&mut self.owner);
        Ok(())
    }

    /// Calls the bus or the followed service and waits for the answer.
    pub fn call(&mut self, call: Call, arguments: &[Argument]) -> Result<Vec<Value>> {
        self.serial = self.serial.wrapping_add(1).max(1);
        let serial = self.serial;
        // For all of it: other programs could send more and more meanwhile.
        let until = Instant::now() + PATIENCE;
        self.stream.write_all(&written(serial, call, arguments))?;
        loop {
            let Some(message) = self.read(Some(until))? else {
                continue;
            };
            if message.answers != Some(serial) || ![ANSWER, ERROR].contains(&message.kind) {
                continue;
            }
            return match message.kind {
                ANSWER => Ok(message.body),
                _ => Err(Error::other("the call failed")),
            };
        }
    }

    /// What was heard since the last call of this, without waiting for more.
    pub fn heard(&mut self) -> Heard {
        std::mem::take(&mut self.heard)
    }

    /// Waits until the followed service says something, however long that
    /// takes.
    pub fn listen(&mut self) -> Result<Heard> {
        while !self.heard.something {
            self.read(None)?;
        }
        Ok(self.heard())
    }

    /// Reads one message. `None`: from somebody who has nothing to say here.
    /// Without a limit the begin of a message may take for ever, but not its
    /// rest.
    fn read(&mut self, until: Option<Instant>) -> Result<Option<Message>> {
        let mut start = [0; 16];
        let (first, rest) = start.split_at_mut(1);
        self.fill(first, until)?;
        let until = until.unwrap_or_else(|| Instant::now() + PATIENCE);
        self.fill(rest, Some(until))?;
        let length = length(&start).ok_or_else(|| bad("a strange message"))?;
        if length > LONGEST {
            return self.skip(length - start.len(), until).map(|()| None);
        }
        let mut all = start.to_vec();
        all.resize(length, 0);
        self.fill(all.get_mut(16..).unwrap_or_default(), Some(until))?;
        Ok(self.understand(&all))
    }

    /// Like `read_exact`, with one limit for all of it.
    fn fill(&mut self, mut into: &mut [u8], until: Option<Instant>) -> Result<()> {
        while !into.is_empty() {
            let left = until.map(|until| until.saturating_duration_since(Instant::now()));
            if left.is_some_and(|left| left.is_zero()) {
                return Err(ErrorKind::TimedOut.into());
            }
            self.stream.set_read_timeout(left)?;
            match self.stream.read(into) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(count) => into = into.get_mut(count..).unwrap_or_default(),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn skip(&mut self, mut left: usize, until: Instant) -> Result<()> {
        let mut nowhere = [0; 4096];
        while left > 0 {
            let part = left.min(nowhere.len());
            self.fill(nowhere.get_mut(..part).unwrap_or_default(), Some(until))?;
            left -= part;
        }
        Ok(())
    }

    /// The bus writes the sender into every message, so nobody can pretend.
    fn understand(&mut self, all: &[u8]) -> Option<Message> {
        let mut message = head(all)?;
        let from_bus = message.sender == BUS.to;
        let from_service = !self.owner.is_empty() && message.sender == self.owner;
        if !from_bus && !from_service {
            return None;
        }
        message.read_body(all)?;
        if message.kind != SIGNAL {
            return Some(message);
        }
        let changed = from_bus && message.member == CHANGED;
        if let (true, [Value::Text(name), _, Value::Text(owner)]) = (changed, &message.body[..]) {
            if *name == self.service {
                owner.clone_into(&mut self.owner);
                self.heard.something = true;
            }
        }
        if from_service {
            self.heard.something = true;
            self.heard.urgent |= (self.is_urgent)(&message);
        }
        Some(message)
    }
}
