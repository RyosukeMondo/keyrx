//! Which window is in front, seen from a desktop session: for `keyrx apps`,
//! never in the service. Which source belongs to which desktop, and why, is in
//! `docs/rebuild/21-linux-host.md`.

mod wayland;
mod x11;

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use keyrx_host::in_front::{Eye, May};
use keyrx_host::protocol::Reason;

/// How long the desktop may take for an answer.
const PATIENCE: Duration = Duration::from_secs(4);
/// Finds the desktop of this session.
///
/// # Errors
///
/// When there is none, or it does not let this program in.
pub fn open(may: May) -> std::result::Result<Box<dyn Eye>, Reason> {
    let set = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
    // X11 is there on most Wayland desktops, too, but it knows only the
    // programs that use it.
    if let Some(name) = set("WAYLAND_DISPLAY") {
        let folder = set("XDG_RUNTIME_DIR").unwrap_or_default();
        let desktop = set("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let eye = wayland::Wayland::open(&std::path::Path::new(&folder).join(&name), &desktop, may);
        let eye = eye.map_err(|e| failed(&format!("Wayland ({name})"), &e))?;
        return Ok(Box::new(eye));
    }
    if let Some(name) = set("DISPLAY") {
        let eye = x11::X11::open(&name).map_err(|e| failed(&format!("X11 ({name})"), &e))?;
        return Ok(Box::new(eye));
    }
    let why = "this is no desktop session: neither WAYLAND_DISPLAY nor DISPLAY is set";
    Err(Reason::other(why))
}

fn failed(desktop: &str, error: &Error) -> Reason {
    match error.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => Reason::DesktopSilent,
        _ => Reason::other(format!("{desktop}: {error}")),
    }
}

fn silent() -> Error {
    ErrorKind::TimedOut.into()
}

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what.to_owned())
}

/// Bytes to and from a desktop. A message can come in parts and the waiting can
/// end in the middle of one, so what came is kept until it is whole.
struct Line {
    stream: UnixStream,
    got: Vec<u8>,
}

impl Line {
    fn new(stream: UnixStream) -> Result<Self> {
        stream.set_write_timeout(Some(PATIENCE))?;
        let got = Vec::new();
        Ok(Self { stream, got })
    }

    fn send(&mut self, bytes: &[u8]) -> Result<()> {
        self.stream.write_all(bytes)
    }

    /// Waits for more. `false`: nothing came until then.
    fn more(&mut self, until: Instant) -> Result<bool> {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(false);
        }
        self.stream.set_read_timeout(Some(left))?;
        let mut part = [0; 4096];
        match self.stream.read(&mut part) {
            Ok(0) => Err(ErrorKind::UnexpectedEof.into()),
            Ok(count) => {
                self.got.extend(part.iter().take(count));
                Ok(true)
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => Ok(true),
            Err(e) if [ErrorKind::WouldBlock, ErrorKind::TimedOut].contains(&e.kind()) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// The next message, if all of it is there before `until`. `length` says how
    /// long it is as soon as its begin can tell.
    fn message(
        &mut self,
        until: Instant,
        length: fn(&[u8]) -> Result<Option<usize>>,
    ) -> Result<Option<Vec<u8>>> {
        loop {
            if let Some(length) = length(&self.got)? {
                if self.got.len() >= length {
                    let rest = self.got.split_off(length);
                    return Ok(Some(std::mem::replace(&mut self.got, rest)));
                }
            }
            if !self.more(until)? {
                return Ok(None);
            }
        }
    }
}

/// A number of the byte order of this computer.
fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_ne_bytes(four.try_into().ok()?))
}

fn half(bytes: &[u8], at: usize) -> Option<u16> {
    let two = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_ne_bytes(two.try_into().ok()?))
}

/// The next multiple of four.
const fn padded(length: usize) -> usize {
    length.div_ceil(4) * 4
}
