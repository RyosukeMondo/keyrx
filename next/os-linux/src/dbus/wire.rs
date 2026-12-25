//! Messages as bytes.

/// How deep values may be nested.
const DEEPEST: u32 = 16;

pub const CALL: u8 = 1;
pub const ANSWER: u8 = 2;
pub const ERROR: u8 = 3;
pub const SIGNAL: u8 = 4;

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
    pub kind: u8,
    pub serial: u32,
    pub answers: Option<u32>,
    pub path: String,
    pub interface: String,
    pub member: String,
    /// The connection it came from, as the bus says.
    pub sender: String,
    /// See [`Message::read_body`].
    pub body: Vec<Value>,
    signature: String,
    body_at: usize,
}

/// Whom to call.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub to: &'a str,
    pub path: &'a str,
    pub interface: &'a str,
    pub member: &'a str,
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
pub fn length(start: &[u8]) -> Option<usize> {
    let mut reader = reader(start)?;
    reader.at = 4;
    let body = reader.number(4)?;
    reader.at = 12;
    let fields = reader.number(4)?;
    let head = 16 + usize::try_from(fields).ok()?;
    head.next_multiple_of(8)
        .checked_add(usize::try_from(body).ok()?)
}

/// Everything but the body.
pub fn head(all: &[u8]) -> Option<Message> {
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
            (7, _) => message.sender = text()?,
            (8, _) => message.signature = text()?,
            _ => {}
        }
    }
    reader.align(8)?;
    message.body_at = reader.at;
    Some(message)
}

impl Message {
    /// Reads the body out of the same bytes. `None` if it makes no sense.
    pub fn read_body(&mut self, all: &[u8]) -> Option<()> {
        let mut reader = reader(all)?;
        reader.at = self.body_at;
        let mut signature = self.signature.as_str();
        while !signature.is_empty() {
            self.body.push(reader.value(&mut signature, DEEPEST)?);
        }
        Some(())
    }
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
                    let (before, mut again) = (self.at, one);
                    values.push(self.value(&mut again, deep)?);
                    // Else it would never end. No type is without bytes.
                    (self.at > before).then_some(())?;
                }
                *signature = after_one(one)?;
                Value::Many(values)
            }
            '(' | '{' => {
                self.align(8)?;
                // The specification forbids empty ones.
                let mut values = vec![self.value(signature, deep)?];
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

/// What a call can bring along.
#[derive(Clone, Copy)]
pub enum Argument<'a> {
    Text(&'a str),
    Number(u32),
    /// `i`.
    Signed(i32),
    /// `as`, without any.
    NoTexts,
    /// `a{sv}` with one byte in it, or none.
    Hint(Option<(&'a str, u8)>),
}

impl Argument<'_> {
    const fn signature(self) -> &'static str {
        match self {
            Self::Text(_) => "s",
            Self::Number(_) => "u",
            Self::Signed(_) => "i",
            Self::NoTexts => "as",
            Self::Hint(_) => "a{sv}",
        }
    }

    fn put(self, out: &mut Vec<u8>) {
        if let Self::Text(text) = self {
            return put_text(out, text);
        }
        pad(out, 4);
        match self {
            Self::Text(_) => {}
            Self::Number(number) => out.extend(number.to_le_bytes()),
            Self::Signed(number) => out.extend(number.to_le_bytes()),
            Self::NoTexts => put_length(out, 0),
            Self::Hint(hint) => {
                let mut entry = Vec::new();
                if let Some((name, byte)) = hint {
                    put_text(&mut entry, name);
                    entry.extend([1, b'y', 0, byte]);
                }
                put_length(out, entry.len());
                // Entries begin at 8, and that space does not count.
                pad(out, 8);
                out.extend(entry);
            }
        }
    }
}

pub fn written(serial: u32, call: Call, arguments: &[Argument]) -> Vec<u8> {
    let mut body = Vec::new();
    arguments.iter().for_each(|one| one.put(&mut body));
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
    let signature: String = arguments.iter().map(|one| one.signature()).collect();
    if !signature.is_empty() {
        pad(&mut fields, 8);
        fields.extend([8, 1, b'g', 0]);
        fields.extend(u8::try_from(signature.len()));
        fields.extend(signature.as_bytes());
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
mod tests;
