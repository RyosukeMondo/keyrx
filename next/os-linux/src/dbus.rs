//! As much of D-Bus as asking logind needs: calls with texts, answers and
//! signals. See <https://dbus.freedesktop.org/doc/dbus-specification.html>.
//!
//! A library for all of it would bring dozens of crates into the process that
//! sees every key.

use std::collections::VecDeque;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::time::Duration;

/// How long an answer may take.
const PATIENCE: Duration = Duration::from_secs(5);
/// Longer than anything logind says; the bus itself allows 128 MB.
const LONGEST: usize = 1 << 20;
/// How deep values may be nested.
const DEEPEST: u32 = 16;

const CALL: u8 = 1;
const ANSWER: u8 = 2;
const ERROR: u8 = 3;
const SIGNAL: u8 = 4;

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Bool(bool),
    Number(u64),
    Text(String),
    /// An array, a struct or an entry of a dictionary.
    Many(Vec<Value>),
}

impl Value {
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn many(&self) -> &[Self] {
        match self {
            Self::Many(values) => values,
            _ => &[],
        }
    }

    /// The entry of a dictionary with texts as keys.
    pub fn get(&self, key: &str) -> Option<&Self> {
        self.many().iter().find_map(|entry| match entry.many() {
            [name, value] if name.text() == Some(key) => Some(value),
            _ => None,
        })
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Message {
    kind: u8,
    serial: u32,
    answers: Option<u32>,
    pub path: String,
    pub interface: String,
    pub member: String,
    pub body: Vec<Value>,
}

/// Whom to call.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub to: &'a str,
    pub path: &'a str,
    pub interface: &'a str,
    pub member: &'a str,
}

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

/// Numbers in the order of the bytes that the first one says.
fn reader(all: &[u8]) -> Option<Reader<'_>> {
    let big = match all.first()? {
        b'l' => false,
        b'B' => true,
        _ => return None,
    };
    Some(Reader { all, at: 0, big })
}

/// Of the whole message, from its first 16 bytes.
fn length(start: &[u8]) -> Option<usize> {
    let mut reader = reader(start)?;
    reader.at = 4;
    let body = reader.number(4)?;
    reader.at = 12;
    let fields = reader.number(4)?;
    let head = 16 + usize::try_from(fields).ok()?;
    head.next_multiple_of(8)
        .checked_add(usize::try_from(body).ok()?)
}

fn parsed(all: &[u8]) -> Option<Message> {
    let mut reader = reader(all)?;
    let mut message = Message {
        kind: *all.get(1)?,
        ..Message::default()
    };
    if ![CALL, ANSWER, ERROR, SIGNAL].contains(&message.kind) {
        return Some(message);
    }
    reader.at = 8;
    message.serial = u32::try_from(reader.number(4)?).ok()?;
    let mut signature = String::new();
    for field in reader.value(&mut "a(yv)", DEEPEST)?.many() {
        let [Value::Number(code), value] = field.many() else {
            return None;
        };
        let text = || value.text().map(str::to_owned);
        match (code, value) {
            (1, _) => message.path = text()?,
            (2, _) => message.interface = text()?,
            (3, _) => message.member = text()?,
            (5, Value::Number(serial)) => message.answers = u32::try_from(*serial).ok(),
            (8, _) => signature = text()?,
            _ => {}
        }
    }
    reader.align(8)?;
    let mut signature = signature.as_str();
    while !signature.is_empty() {
        message.body.push(reader.value(&mut signature, DEEPEST)?);
    }
    Some(message)
}

struct Reader<'a> {
    all: &'a [u8],
    at: usize,
    big: bool,
}

impl<'a> Reader<'a> {
    fn align(&mut self, to: usize) -> Option<()> {
        self.at = self.at.next_multiple_of(to);
        (self.at <= self.all.len()).then_some(())
    }

    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let bytes = self.all.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }

    fn number(&mut self, size: usize) -> Option<u64> {
        self.align(size)?;
        let bytes = self.bytes(size)?.iter();
        let add = |sum: u64, byte: &u8| sum << 8 | u64::from(*byte);
        Some(if self.big {
            bytes.fold(0, add)
        } else {
            bytes.rev().fold(0, add)
        })
    }

    /// With its length before it and a zero after it.
    fn text(&mut self, size: usize) -> Option<String> {
        let length = usize::try_from(self.number(size)?).ok()?;
        let text = std::str::from_utf8(self.bytes(length)?).ok()?.to_owned();
        self.bytes(1)?;
        Some(text)
    }

    /// Reads the first type of `signature` and takes it off.
    fn value(&mut self, signature: &mut &str, deep: u32) -> Option<Value> {
        let deep = deep.checked_sub(1)?;
        let kind = signature.chars().next()?;
        *signature = signature.get(1..)?;
        Some(match kind {
            'y' => Value::Number(self.number(1)?),
            'n' | 'q' => Value::Number(self.number(2)?),
            'i' | 'u' | 'h' => Value::Number(self.number(4)?),
            'x' | 't' | 'd' => Value::Number(self.number(8)?),
            'b' => Value::Bool(self.number(4)? != 0),
            's' | 'o' => Value::Text(self.text(4)?),
            'g' => Value::Text(self.text(1)?),
            'v' => {
                let inner = self.text(1)?;
                self.value(&mut inner.as_str(), deep)?
            }
            'a' => {
                let length = usize::try_from(self.number(4)?).ok()?;
                self.align(alignment(signature))?;
                let end = self.at.checked_add(length)?;
                let one = *signature;
                let mut values = Vec::new();
                while self.at < end {
                    let mut again = one;
                    values.push(self.value(&mut again, deep)?);
                }
                *signature = after_one(one)?;
                Value::Many(values)
            }
            '(' | '{' => {
                self.align(8)?;
                let mut values = Vec::new();
                while !signature.starts_with([')', '}']) {
                    values.push(self.value(signature, deep)?);
                }
                *signature = signature.get(1..)?;
                Value::Many(values)
            }
            _ => return None,
        })
    }
}

fn alignment(signature: &str) -> usize {
    match signature.chars().next() {
        Some('n' | 'q') => 2,
        Some('i' | 'u' | 'h' | 'b' | 's' | 'o' | 'a') => 4,
        Some('x' | 't' | 'd' | '(' | '{') => 8,
        _ => 1,
    }
}

/// What is left of a signature after its first whole type.
fn after_one(signature: &str) -> Option<&str> {
    let mut open = 0u32;
    for (at, kind) in signature.char_indices() {
        match kind {
            '(' | '{' => open += 1,
            ')' | '}' => open = open.checked_sub(1)?,
            'a' => continue,
            _ => {}
        }
        if open == 0 {
            return signature.get(at + 1..);
        }
    }
    None
}

fn written(serial: u32, call: Call, arguments: &[&str]) -> Vec<u8> {
    let mut body = Vec::new();
    arguments.iter().for_each(|text| put_text(&mut body, text));
    let mut fields = Vec::new();
    let texts = [
        (1, b'o', call.path),
        (2, b's', call.interface),
        (3, b's', call.member),
        (6, b's', call.to),
    ];
    for (code, kind, text) in texts {
        pad(&mut fields, 8);
        fields.extend([code, 1, kind, 0]);
        put_text(&mut fields, text);
    }
    if !arguments.is_empty() {
        pad(&mut fields, 8);
        fields.extend([8, 1, b'g', 0]);
        fields.extend(u8::try_from(arguments.len()));
        fields.extend(arguments.iter().map(|_| b's'));
        fields.push(0);
    }
    let mut all = vec![b'l', CALL, 0, 1];
    put_length(&mut all, body.len());
    all.extend(serial.to_le_bytes());
    put_length(&mut all, fields.len());
    all.extend(fields);
    pad(&mut all, 8);
    all.extend(body);
    all
}

fn pad(out: &mut Vec<u8>, to: usize) {
    out.resize(out.len().next_multiple_of(to), 0);
}

/// Only short things are sent.
fn put_length(out: &mut Vec<u8>, length: usize) {
    out.extend(u32::try_from(length).unwrap_or(u32::MAX).to_le_bytes());
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    pad(out, 4);
    put_length(out, text.len());
    out.extend(text.as_bytes());
    out.push(0);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const CALLED: Call = Call {
        to: "a.b",
        path: "/x",
        interface: "c.d",
        member: "Go",
    };

    #[test]
    fn what_is_written_can_be_read() {
        let bytes = written(7, CALLED, &["one", "", "drei"]);
        assert_eq!(length(&bytes), Some(bytes.len()));
        let read = parsed(&bytes).unwrap();
        assert_eq!((read.serial, read.member.as_str()), (7, "Go"));
        let texts: Vec<_> = read.body.iter().filter_map(Value::text).collect();
        assert_eq!(texts, ["one", "", "drei"]);
    }

    #[test]
    fn a_dictionary_with_values_of_many_types() {
        let mut body = vec![0; 4];
        for (name, kind, value) in [("Active", 'b', &[1, 0, 0, 0][..]), ("T", 'q', &[5, 1])] {
            pad(&mut body, 8);
            put_text(&mut body, name);
            body.extend([1, kind as u8, 0]);
            pad(&mut body, value.len());
            body.extend(value);
        }
        // The length does not count the space before the first entry.
        let length = u32::try_from(body.len() - 8).unwrap().to_le_bytes();
        body.splice(..4, length);
        let mut reader = Reader {
            all: &body,
            at: 0,
            big: false,
        };
        let value = reader.value(&mut "a{sv}", DEEPEST).unwrap();
        assert_eq!(value.get("Active"), Some(&Value::Bool(true)));
        assert_eq!(value.get("T"), Some(&Value::Number(261)));
        assert_eq!(value.get("None"), None);
    }

    #[test]
    fn nonsense_is_refused_and_ends() {
        let good = written(7, CALLED, &["one"]);
        for at in 0..good.len() {
            assert!(parsed(good.get(..at).unwrap()).is_none(), "cut at {at}");
            for byte in [0, 1, 7, 0x7f, 0xff] {
                let mut bytes = good.clone();
                *bytes.get_mut(at).unwrap() = byte;
                // Whatever it says, it comes back without a panic.
                let _ = (length(&bytes), parsed(&bytes));
            }
        }
        let deep = "a".repeat(300);
        let zeros = vec![0; 4000];
        let mut reader = reader(b"l").unwrap();
        reader.all = &zeros;
        reader.value(&mut deep.as_str(), DEEPEST);
        assert!(reader.at < 100);
        assert_eq!(after_one("a{s(ov)}us"), Some("us"));
        assert_eq!(after_one("a{s"), None);
    }
}
