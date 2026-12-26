//! Wayland: a compositor tells of its windows only by a protocol for docks and
//! the like. There are two, and one of them is enough:
//! `zwlr_foreign_toplevel_manager_v1` (sway and its relatives) and
//! `org_kde_plasma_window_management` (KDE). GNOME has none.
//!
//! Both send the titles of the windows, too. They are skipped unread.
//!
//! As much of the protocol as that needs:
//! <https://wayland.freedesktop.org/docs/html/ch04.html>.

use std::collections::BTreeMap;
use std::io::Result;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use keyrx_host::in_front::{Eye, May, Seen};
use keyrx_host::protocol::Reason;

use super::{bad, padded, silent, word, Line, PATIENCE};

const DISPLAY: u32 = 1;
const REGISTRY: u32 = 2;

const WLR: &str = "zwlr_foreign_toplevel_manager_v1";
const KDE: &str = "org_kde_plasma_window_management";
/// From here on KWin has names for its windows that stay (`get_window_by_uuid`),
/// and nothing newer is needed. Older ones cannot be asked any more.
const KDE_VERSION: u32 = 17;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Wlr,
    Kde,
}

#[derive(Default)]
struct Window {
    app: String,
    active: bool,
    /// What the compositor has said and not finished yet (wlr only).
    next: (Option<String>, Option<bool>),
}

pub struct Wayland {
    line: Line,
    /// Numbers of objects: the next new one, and those the server gave back.
    new: u32,
    free: Vec<u32>,
    offers: Vec<(u32, String, u32)>,
    /// The protocol that is used, and the object that has it.
    kind: Option<Kind>,
    manager: u32,
    /// Why nothing will ever be known, if there is no `kind`.
    why: Reason,
    windows: BTreeMap<u32, Window>,
    changed: bool,
}

fn length(got: &[u8]) -> Result<Option<usize>> {
    match word(got, 4).map(|w| (w >> 16) as usize) {
        Some(length) if length < 8 => Err(bad("a strange message")),
        length => Ok(length),
    }
}

/// A text or an array: how long it is, then its bytes.
fn bytes(body: &[u8], at: usize) -> Option<&[u8]> {
    let length = word(body, at)? as usize;
    body.get(at + 4..(at + 4).checked_add(length)?)
}

fn text(body: &[u8], at: usize) -> Option<String> {
    let text = bytes(body, at)?;
    let text = text.strip_suffix(&[0]).unwrap_or(text);
    Some(String::from_utf8_lossy(text).into_owned())
}

/// As it is written into a request.
fn written(text: &str) -> Vec<u8> {
    let length = text.len() + 1;
    let mut all = u32::try_from(length).unwrap_or(0).to_ne_bytes().to_vec();
    all.extend(text.as_bytes());
    all.resize(4 + padded(length), 0);
    all
}

fn why_not(desktop: &str, may: May) -> Reason {
    let is = |name: &str| desktop.to_lowercase().contains(name);
    if is("gnome") {
        Reason::GnomeWayland
    } else if is("kde") && may.ask_kde {
        Reason::KdeDesktopFile
    } else if is("kde") {
        Reason::KdeSwitchedOff
    } else {
        Reason::DesktopTellsNobody
    }
}

impl Wayland {
    pub fn open(socket: &Path, desktop: &str, may: May) -> Result<Self> {
        let mut this = Self {
            line: Line::new(UnixStream::connect(socket)?)?,
            new: REGISTRY + 1,
            free: Vec::new(),
            offers: Vec::new(),
            kind: None,
            manager: 0,
            why: why_not(desktop, may),
            windows: BTreeMap::new(),
            changed: true,
        };
        this.send(DISPLAY, 1, &REGISTRY.to_ne_bytes())?;
        if !this.settle()? {
            return Err(silent());
        }
        let kinds = [
            (WLR, Kind::Wlr, 1, 1),
            (KDE, Kind::Kde, KDE_VERSION, KDE_VERSION),
        ];
        for (name, kind, least, version) in kinds {
            let mut offers = this.offers.iter();
            let offer = offers.find(|(_, n, has)| n == name && *has >= least);
            if kind == Kind::Kde && !may.ask_kde {
                if offer.is_some() {
                    this.why = Reason::KdeSwitchedOff;
                }
                continue;
            }
            if let Some(&(number, ..)) = offer {
                this.manager = this.number();
                let mut bind = number.to_ne_bytes().to_vec();
                bind.extend(written(name));
                bind.extend(version.to_ne_bytes());
                bind.extend(this.manager.to_ne_bytes());
                this.kind = Some(kind);
                this.send(REGISTRY, 0, &bind)?;
                break;
            }
        }
        this.offers.clear();
        Ok(this)
    }

    fn send(&mut self, object: u32, request: u32, body: &[u8]) -> Result<()> {
        let length = u32::try_from(8 + body.len()).unwrap_or(0);
        let mut all = object.to_ne_bytes().to_vec();
        all.extend((length << 16 | request).to_ne_bytes());
        all.extend(body);
        self.line.send(&all)
    }

    fn number(&mut self) -> u32 {
        self.free.pop().unwrap_or_else(|| {
            self.new += 1;
            self.new - 1
        })
    }

    /// Waits until the compositor has said everything it had to say.
    /// `false`: it does not answer.
    fn settle(&mut self) -> Result<bool> {
        let callback = self.number();
        self.send(DISPLAY, 0, &callback.to_ne_bytes())?;
        let until = Instant::now() + PATIENCE;
        while let Some(object) = self.next(until)? {
            if object == callback {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Reads and handles one message. The object that sent it.
    fn next(&mut self, until: Instant) -> Result<Option<u32>> {
        let Some(message) = self.line.message(until, length)? else {
            return Ok(None);
        };
        let object = word(&message, 0).unwrap_or(0);
        let event = word(&message, 4).unwrap_or(0) & 0xffff;
        let body = message.get(8..).unwrap_or_default();
        match (object, event) {
            (DISPLAY, 0) => return Err(bad("the desktop refused a request")),
            (DISPLAY, 1) => self.free.extend(word(body, 0)),
            (REGISTRY, 0) => self.offer(body),
            (object, event) if object == self.manager => self.manager(event, body)?,
            (window, event) if self.windows.contains_key(&window) => {
                self.window(window, event, body)?;
            }
            _ => {}
        }
        Ok(Some(object))
    }

    fn offer(&mut self, body: &[u8]) {
        let (Some(number), Some(name)) = (word(body, 0), text(body, 4)) else {
            return;
        };
        let version = word(body, 8 + padded(name.len() + 1)).unwrap_or(0);
        if [WLR, KDE].contains(&name.as_str()) {
            self.offers.push((number, name, version));
        }
    }

    fn manager(&mut self, event: u32, body: &[u8]) -> Result<()> {
        match (self.kind, event) {
            // A window; the server chose the number.
            (Some(Kind::Wlr), 0) => {
                self.windows
                    .extend(word(body, 0).map(|w| (w, Window::default())));
            }
            (Some(Kind::Wlr), 1) => return Err(bad("the desktop tells no more")),
            // A window with a name; it has to be asked for.
            (Some(Kind::Kde), 4) => {
                if let Some(name) = text(body, 4) {
                    let window = self.number();
                    let mut ask = window.to_ne_bytes().to_vec();
                    ask.extend(written(&name));
                    self.windows.insert(window, Window::default());
                    self.send(self.manager, 2, &ask)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn window(&mut self, number: u32, event: u32, body: &[u8]) -> Result<()> {
        let Some(window) = self.windows.get_mut(&number) else {
            return Ok(());
        };
        let (mut app, mut active, mut gone) = (None, None, false);
        // Event 0 is the title in both.
        match (self.kind, event) {
            (Some(Kind::Wlr), 1) => window.next.0 = text(body, 0),
            (Some(Kind::Wlr), 4) => {
                const ACTIVATED: u32 = 2;
                let states = bytes(body, 0).unwrap_or_default();
                let mut states = (0..states.len() / 4).filter_map(|i| word(states, i * 4));
                window.next.1 = Some(states.any(|state| state == ACTIVATED));
            }
            (Some(Kind::Wlr), 5) => (app, active) = std::mem::take(&mut window.next),
            (Some(Kind::Wlr), 6) | (Some(Kind::Kde), 5) => gone = true,
            (Some(Kind::Kde), 1) => app = text(body, 0),
            (Some(Kind::Kde), 2) => active = word(body, 0).map(|flags| flags & 1 != 0),
            _ => return Ok(()),
        }
        let changes = app.as_ref().is_some_and(|app| *app != window.app)
            || active.is_some_and(|active| active != window.active);
        self.changed |= gone || changes;
        if let Some(app) = app {
            window.app = app;
        }
        window.active = active.unwrap_or(window.active);
        if gone {
            self.windows.remove(&number);
            // `destroy` has the same place in both.
            self.send(number, 7, &[])?;
        }
        Ok(())
    }

    fn seen(&self) -> Seen {
        if self.kind.is_none() {
            return Seen::Unknown(self.why.clone());
        }
        in_front(self.windows.values())
    }
}

fn in_front<'a>(windows: impl Iterator<Item = &'a Window>) -> Seen {
    let mut active = windows.filter(|w| w.active).peekable();
    if active.peek().is_none() {
        return Seen::Nothing;
    }
    match active.find(|w| !w.app.is_empty()) {
        Some(window) => Seen::Program(window.app.clone()),
        None => Seen::Unknown(Reason::ProgramWithoutName),
    }
}

impl Eye for Wayland {
    fn look(&mut self, within: Duration) -> Result<Seen> {
        let until = Instant::now() + within;
        while !self.changed && self.next(until)?.is_some() {}
        self.changed = false;
        // A window that is asked for tells about itself after that.
        let answers = self.settle()? && self.settle()?;
        Ok(if answers {
            self.seen()
        } else {
            Seen::Unknown(Reason::DesktopSilent)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_without_a_name_is_not_no_window() {
        let window = |app: &str, active| Window {
            app: app.into(),
            active,
            ..Window::default()
        };
        let nameless = Seen::Unknown(Reason::ProgramWithoutName);
        for (windows, seen) in [
            (vec![], Seen::Nothing),
            (vec![window("a", false), window("", false)], Seen::Nothing),
            (vec![window("a", false), window("", true)], nameless),
            (
                vec![window("", true), window("b", true)],
                Seen::Program("b".into()),
            ),
        ] {
            assert_eq!(in_front(windows.iter()), seen);
        }
    }
}
