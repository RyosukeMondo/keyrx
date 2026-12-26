//! X11: the window manager writes the window in front on the root window
//! (`_NET_ACTIVE_WINDOW`), and each window has the names of its program
//! (`WM_CLASS`). Titles are never asked for.
//!
//! As much of the protocol as that needs:
//! <https://www.x.org/releases/current/doc/xproto/x11protocol.html>, and
//! <https://specifications.freedesktop.org/wm-spec/latest/>.

use std::io::Result;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use keyrx_host::in_front::{Eye, Seen};
use keyrx_host::protocol::Reason;

use super::{bad, half, padded, silent, word, Line, PATIENCE};

const CHANGE_ATTRIBUTES: u8 = 2;
const INTERN_ATOM: u8 = 16;
const GET_PROPERTY: u8 = 20;
const EVENT_MASK: u32 = 0x800;
const PROPERTY_CHANGES: u32 = 0x40_0000;
const WM_CLASS: u32 = 67;

const ERROR: u8 = 0;
const REPLY: u8 = 1;
const PROPERTY_NOTIFY: u8 = 28;
const GENERIC_EVENT: u8 = 35;

/// Longer than any answer to what is asked here.
const LONGEST: usize = 1 << 19;
const COOKIE: &[u8] = b"MIT-MAGIC-COOKIE-1";

pub struct X11 {
    line: Line,
    sequence: u16,
    root: u32,
    active: u32,
    manager: u32,
    supported: u32,
    changed: bool,
}

/// What was said to a question; `None`: that the window is gone.
type Answer = Option<Vec<u8>>;

/// `:1` and `unix:1.0`: the number of the display and that of the screen.
fn numbers(display: &str) -> Option<(u32, usize)> {
    let (host, numbers) = display.rsplit_once(':')?;
    let (number, screen) = numbers.split_once('.').unwrap_or((numbers, "0"));
    let is_here = host.is_empty() || host == "unix";
    is_here.then_some((number.parse().ok()?, screen.parse().ok()?))
}

/// The cookie for a display in a file of `xauth`.
fn cookie(file: &[u8], display: u32) -> Option<Vec<u8>> {
    /// "Every host", and this one.
    const FAMILIES: [u16; 2] = [0xffff, 256];
    let mut left = file;
    let take = |left: &mut &[u8]| -> Option<Vec<u8>> {
        let (length, rest) = left.split_at_checked(2)?;
        let length = u16::from_be_bytes(length.try_into().ok()?);
        let (field, rest) = rest.split_at_checked(length.into())?;
        *left = rest;
        Some(field.to_vec())
    };
    loop {
        let (family, rest) = left.split_at_checked(2)?;
        let family = u16::from_be_bytes(family.try_into().ok()?);
        left = rest;
        let _host = take(&mut left)?;
        let (number, name, data) = (take(&mut left)?, take(&mut left)?, take(&mut left)?);
        let is_it = number.is_empty() || number == display.to_string().into_bytes();
        if is_it && name == COOKIE && FAMILIES.contains(&family) {
            return Some(data);
        }
    }
}

fn connect(display: u32) -> Result<UnixStream> {
    let path = format!("/tmp/.X11-unix/X{display}");
    UnixStream::connect(&path).or_else(|e| {
        let hidden = SocketAddr::from_abstract_name(&path)?;
        UnixStream::connect_addr(&hidden).map_err(|_| e)
    })
}

fn length(got: &[u8]) -> Result<Option<usize>> {
    let (Some(kind), Some(extra)) = (got.first(), word(got, 4)) else {
        return Ok(None);
    };
    // The highest bit: another program sent it.
    let has_more = [REPLY, GENERIC_EVENT].contains(&(kind & 0x7f));
    let extra = if has_more { extra as usize * 4 } else { 0 };
    if extra > LONGEST {
        return Err(bad("a strange message"));
    }
    Ok(Some(32 + extra))
}

fn setup_length(got: &[u8]) -> Result<Option<usize>> {
    Ok(half(got, 6).map(|extra| 8 + usize::from(extra) * 4))
}

/// The root window of a screen, from the greeting of the server.
fn root(greeting: &[u8], screen: usize) -> Option<u32> {
    let vendor = padded(half(greeting, 24)?.into());
    let formats = usize::from(*greeting.get(29)?) * 8;
    let mut at = 40 + vendor + formats;
    for _ in 0..screen {
        let depths = *greeting.get(at + 39)?;
        at += 40;
        for _ in 0..depths {
            at += 8 + usize::from(half(greeting, at + 2)?) * 24;
        }
    }
    word(greeting, at)
}

impl X11 {
    pub fn open(display: &str) -> Result<Self> {
        let numbers = numbers(display);
        let (display, screen) = numbers.ok_or_else(|| bad("not a display of this computer"))?;
        let mut line = Line::new(connect(display)?)?;
        let home = || Some(PathBuf::from(std::env::var_os("HOME")?).join(".Xauthority"));
        let file = std::env::var_os("XAUTHORITY").map(PathBuf::from);
        let file = file.or_else(home).and_then(|f| std::fs::read(f).ok());
        let data = file.and_then(|f| cookie(&f, display)).unwrap_or_default();
        let name = if data.is_empty() { &[] } else { COOKIE };
        let order = if cfg!(target_endian = "little") {
            b'l'
        } else {
            b'B'
        };
        let mut hello = vec![order, 0];
        let lengths = [name.len(), data.len()].map(|l| u16::try_from(l).unwrap_or(0));
        for number in [11, 0, lengths[0], lengths[1], 0] {
            hello.extend(number.to_ne_bytes());
        }
        for text in [name, &data] {
            hello.extend(text);
            hello.resize(padded(hello.len()), 0);
        }
        line.send(&hello)?;
        let greeting = line.message(Instant::now() + PATIENCE, setup_length)?;
        let greeting = greeting.ok_or_else(silent)?;
        if greeting.first() != Some(&1) {
            return Err(bad("the server refuses this program (see XAUTHORITY)"));
        }
        let mut this = Self {
            line,
            sequence: 0,
            root: root(&greeting, screen).ok_or_else(|| bad("a strange greeting"))?,
            active: 0,
            manager: 0,
            supported: 0,
            changed: true,
        };
        this.active = this.atom("_NET_ACTIVE_WINDOW")?;
        this.manager = this.atom("_NET_SUPPORTING_WM_CHECK")?;
        this.supported = this.atom("_NET_SUPPORTED")?;
        let events = [this.root, EVENT_MASK, PROPERTY_CHANGES];
        this.send(CHANGE_ATTRIBUTES, &events, &[])?;
        Ok(this)
    }

    fn send(&mut self, kind: u8, words: &[u32], text: &[u8]) -> Result<()> {
        let length = 4 + words.len() * 4 + padded(text.len());
        let mut all = vec![kind, 0];
        all.extend(u16::try_from(length / 4).unwrap_or(0).to_ne_bytes());
        words.iter().for_each(|w| all.extend(w.to_ne_bytes()));
        all.extend(text);
        all.resize(length, 0);
        self.sequence = self.sequence.wrapping_add(1);
        self.line.send(&all)
    }

    /// Remembers whether something changed; the answers to questions that
    /// nobody waits for any more are left out.
    fn next(&mut self, until: Instant) -> Result<Option<Vec<u8>>> {
        let Some(message) = self.line.message(until, length)? else {
            return Ok(None);
        };
        let is_change = message.first().is_some_and(|k| k & 0x7f == PROPERTY_NOTIFY);
        if is_change
            && [self.active, self.manager]
                .map(Some)
                .contains(&word(&message, 8))
        {
            self.changed = true;
        }
        Ok(Some(message))
    }

    /// The answer to what was sent last. The outer `None`: there is none.
    fn answer(&mut self) -> Result<Option<Answer>> {
        let until = Instant::now() + PATIENCE;
        while let Some(message) = self.next(until)? {
            if half(&message, 2) != Some(self.sequence) {
                continue;
            }
            match message.first() {
                Some(&REPLY) => return Ok(Some(Some(message))),
                Some(&ERROR) => return Ok(Some(None)),
                _ => {}
            }
        }
        Ok(None)
    }

    fn atom(&mut self, name: &str) -> Result<u32> {
        // Two numbers of 16 bits; the second one is not used.
        let mut length = [0; 4];
        let short = u16::try_from(name.len()).unwrap_or(0).to_ne_bytes();
        length[..2].copy_from_slice(&short);
        self.send(INTERN_ATOM, &[u32::from_ne_bytes(length)], name.as_bytes())?;
        let atom = self.answer()?.flatten();
        let atom = atom.and_then(|a| word(&a, 8));
        atom.ok_or_else(silent)
    }

    /// What is written on a window; nothing if it is not there.
    fn property(&mut self, window: u32, property: u32) -> Result<Option<Vec<u8>>> {
        let written = self.written_on(window, property)?;
        Ok(written.map(Option::unwrap_or_default))
    }

    /// The same, but the inner `None`: there is no such window.
    fn written_on(&mut self, window: u32, property: u32) -> Result<Option<Option<Vec<u8>>>> {
        // Any type, from the begin, 4 kB at most.
        self.send(GET_PROPERTY, &[window, property, 0, 0, 1024], &[])?;
        let text = |answer: Vec<u8>| {
            let unit = usize::from(answer.get(1).copied().unwrap_or(0)) / 8;
            let length = word(&answer, 16).unwrap_or(0) as usize * unit;
            answer.get(32..32 + length).unwrap_or_default().to_vec()
        };
        Ok(self.answer()?.map(|answer| answer.map(text)))
    }

    /// `None`: the server does not answer.
    fn ask(&mut self) -> Result<Option<Seen>> {
        let unknown = |why| Ok(Some(Seen::Unknown(why)));
        // What a window manager wrote stays there after it ended, but not the
        // window that it made.
        let Some(manager) = self.property(self.root, self.manager)? else {
            return Ok(None);
        };
        let manager = word(&manager, 0).unwrap_or(0);
        let Some(its) = self.property(manager, self.manager)? else {
            return Ok(None);
        };
        if manager == 0 || word(&its, 0) != Some(manager) {
            return unknown(Reason::NoWindowManager);
        }
        let Some(window) = self.property(self.root, self.active)? else {
            return Ok(None);
        };
        let window = match word(&window, 0) {
            // Some take it away while no window has the keyboard, others (such
            // as Openbox) write it for the first window only.
            None => {
                let Some(all) = self.property(self.root, self.supported)? else {
                    return Ok(None);
                };
                let mut all = (0..all.len() / 4).map(|i| word(&all, i * 4));
                if all.any(|atom| atom == Some(self.active)) {
                    return Ok(Some(Seen::Nothing));
                }
                return unknown(Reason::WindowManagerSilent);
            }
            Some(0) => return Ok(Some(Seen::Nothing)),
            Some(window) => window,
        };
        let Some(names) = self.written_on(window, WM_CLASS)? else {
            return Ok(None);
        };
        // Openbox does not take back the window that was closed last.
        let Some(names) = names else {
            return Ok(Some(Seen::Nothing));
        };
        // The name of the program and that of its class, each ended by zero.
        let class = names.split(|b| *b == 0).nth(1).unwrap_or_default();
        let class: String = class.iter().copied().map(char::from).collect();
        if class.is_empty() {
            return unknown(Reason::ProgramWithoutName);
        }
        Ok(Some(Seen::Program(class)))
    }
}

impl Eye for X11 {
    fn look(&mut self, within: Duration) -> Result<Seen> {
        let until = Instant::now() + within;
        while !self.changed && self.next(until)?.is_some() {}
        self.changed = false;
        let seen = self.ask()?;
        Ok(seen.unwrap_or(Seen::Unknown(Reason::DesktopSilent)))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn only_displays_of_this_computer() {
        assert_eq!(numbers(":0"), Some((0, 0)));
        assert_eq!(numbers("unix:12.3"), Some((12, 3)));
        assert_eq!(numbers("localhost:10.0"), None);
        assert_eq!(numbers("x"), None);
        assert_eq!(numbers(":"), None);
    }

    #[test]
    fn the_cookie_of_the_display_is_found() {
        let entry = |family: u16, number: &str, name: &[u8], data: &[u8]| {
            let mut all = family.to_be_bytes().to_vec();
            for field in [b"host", number.as_bytes(), name, data] {
                all.extend(u16::try_from(field.len()).unwrap().to_be_bytes());
                all.extend(field);
            }
            all
        };
        let file = [
            entry(0, "1", COOKIE, b"over the network"),
            entry(256, "2", COOKIE, b"another"),
            entry(256, "1", b"XDM", b"other way"),
            entry(256, "1", COOKIE, b"this"),
        ];
        let file = file.concat();
        assert_eq!(cookie(&file, 1).unwrap(), b"this");
        assert_eq!(cookie(&file, 3), None);
        for end in 0..file.len() {
            assert!(cookie(&file[..end], 1).is_none(), "cut off at {end}");
        }
    }
}
