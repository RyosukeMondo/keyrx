//! What the drivers that mark keys tell: which keyboards, by which names, and
//! what the user should know. Asked again whenever keyboards come and go.
//!
//! `kbdaddid` is the supported one; the driver of this repository is for the
//! test Windows. Both are only asked, never changed.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use crate::marks::theirs::{number_of, read, Listed};
use crate::marks::{Driver, Marked};

/// Why rules for one keyboard are off when there is no driver.
pub const NO_DRIVER: &str = "Windows does not say which keyboard a key is from; rules for single \
                             keyboards need an extra driver, everything else works";
const NO_MARKS: &str = "the driver that says which keyboard a key is from is there, but it marks \
                        no keyboard; everything else works";
const WHY_NO_MARKS: &str = "kbdaddid is there but marks no keyboard: it may have no licence, or \
                            the computer has to be started again";

/// What asking `kbdaddid` gave.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Theirs {
    #[default]
    NotThere,
    /// It is there, but there is no answer. For people.
    Refused(String),
    /// The bytes of its list.
    Answer(Vec<u8>),
}

/// A keyboard that Windows knows, marked or not.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Plugged {
    /// The instance path: another one for each keyboard.
    pub path: String,
    pub hardware_ids: Vec<String>,
    /// What the maker calls it, if it says so.
    pub product: Option<String>,
}

/// What is asked of Windows.
pub trait Drivers: Send {
    fn theirs(&self) -> Theirs;

    /// The numbers of our own driver, by instance path.
    fn ours(&self) -> Vec<(u32, String)>;

    /// Only asked when a driver is there.
    fn plugged(&self) -> Vec<Plugged>;
}

/// What is known about marks.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Seen {
    pub marked: Vec<Marked>,
    /// One of the drivers is there, whether it marks or not.
    pub driver: bool,
    /// A keyboard has no number yet: worth asking again.
    pub undecided: bool,
    pub notes: Vec<String>,
}

impl Seen {
    /// Why no rule for a single keyboard can apply.
    #[must_use]
    pub fn why_none(&self) -> Option<&'static str> {
        match (self.marked.is_empty(), self.driver) {
            (false, _) => None,
            (true, true) => Some(NO_MARKS),
            (true, false) => Some(NO_DRIVER),
        }
    }
}

#[must_use]
pub fn look(drivers: &dyn Drivers) -> Seen {
    let (theirs, ours) = (drivers.theirs(), drivers.ours());
    if theirs == Theirs::NotThere && ours.is_empty() {
        return Seen::default();
    }
    let plugged = drivers.plugged();
    let mut seen = Seen {
        driver: true,
        ..Seen::default()
    };
    for (number, path) in ours {
        let known = plugged.iter().find(|p| p.path.eq_ignore_ascii_case(&path));
        let names = known.map_or_else(|| vec![path.clone()], names_of);
        // The interface says a number that fits, or it says nothing.
        if let Ok(number @ 1..) = u16::try_from(number) {
            let by = Driver::Ours;
            seen.marked.push(Marked { by, number, names });
        }
    }
    match theirs {
        Theirs::NotThere => {}
        Theirs::Refused(why) => seen.notes.push(format!("kbdaddid does not answer: {why}")),
        Theirs::Answer(bytes) => match read(&bytes) {
            Some(list) => add_theirs(&mut seen, &list, &plugged),
            None => seen.notes.push(
                "kbdaddid gives a list that keyrx does not understand; perhaps it is a newer one"
                    .into(),
            ),
        },
    }
    name_apart(&mut seen.marked);
    seen
}

/// How long to wait before asking again.
#[derive(Clone, Copy, Debug)]
pub struct Patience {
    /// Plugging in is many changes in a row: one question after the last.
    pub calm: Duration,
    /// For a keyboard without a number, twice as long each time.
    pub again: Duration,
    pub at_most: Duration,
}

impl Patience {
    pub const USUAL: Self = Self {
        calm: Duration::from_millis(300),
        again: Duration::from_secs(5),
        at_most: Duration::from_secs(60),
    };
}

/// Asks now and after each of `news`, and says what is different. Ends when
/// nobody can send news any more.
pub fn keep_asking(
    drivers: &dyn Drivers,
    news: &Receiver<()>,
    patience: Patience,
    mut say: impl FnMut(Seen),
) {
    /// Changes that never stop must not keep the first one from being seen.
    const IN_A_ROW: u32 = 10;
    let mut said = None;
    let mut again = patience.again;
    loop {
        let seen = look(drivers);
        let undecided = seen.undecided;
        if said.as_ref() != Some(&seen) {
            said = Some(seen.clone());
            say(seen);
        }
        let heard = if undecided {
            news.recv_timeout(again)
        } else {
            news.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match heard {
            Ok(()) => again = patience.again,
            Err(RecvTimeoutError::Timeout) => again = (again * 2).min(patience.at_most),
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if heard.is_ok() {
            let more = |_: &u32| news.recv_timeout(patience.calm).is_ok();
            (0..IN_A_ROW).take_while(more).for_each(drop);
        }
    }
}

/// Whether this device is a part of that one: both have the same `VID` and
/// `PID` in their paths.
#[must_use]
pub fn same_device(part: &str, whole: &str) -> bool {
    /// `VID_046D&PID_C31C`
    const LENGTH: usize = 17;
    let model = |path: &str| {
        let path = path.to_ascii_uppercase();
        let at = path.find("VID_")?;
        path.get(at..at + LENGTH).map(str::to_owned)
    };
    model(part).is_some_and(|part| model(whole) == Some(part))
}

fn add_theirs(seen: &mut Seen, list: &[Listed], plugged: &[Plugged]) {
    let ours: Vec<String> = seen.marked.iter().filter_map(path_of).collect();
    let mut any = false;
    for listed in list {
        let one = the_one(listed, plugged);
        let names = one.map_or_else(|| vec![listed.hardware_id.clone()], names_of);
        let name = names.first().cloned().unwrap_or_default();
        if listed.changes_keys {
            seen.notes.push(format!(
                "kbdaddid itself gives keys of \"{name}\" other meanings; keyrx sees them after that"
            ));
        }
        let Some(number) = listed.number else {
            seen.undecided = true;
            continue;
        };
        any = true;
        // With both drivers ours is the last that writes on its keyboards.
        if one.is_none_or(|one| !ours.contains(&one.path)) {
            let by = Driver::KbdAddId;
            seen.marked.push(Marked { by, number, names });
        }
    }
    if !any {
        seen.notes.push(WHY_NO_MARKS.into());
    } else if seen.undecided {
        let note = "kbdaddid has no number yet for one keyboard: rules for it alone are off";
        seen.notes.push(note.into());
    }
}

/// The list names a model only. Its number is made from the instance path, so
/// it leads to one keyboard, if that one also is of this model.
fn the_one<'a>(listed: &Listed, plugged: &'a [Plugged]) -> Option<&'a Plugged> {
    let is_it = |one: &&Plugged| {
        let mut ids = one.hardware_ids.iter();
        let same_model = ids.any(|id| id.eq_ignore_ascii_case(&listed.hardware_id));
        let path = [one.path.clone(), one.path.to_uppercase()];
        let number = listed.number;
        same_model && path.iter().any(|path| Some(number_of(path)) == number)
    };
    let mut found = plugged.iter().filter(is_it);
    let first = found.next();
    first.filter(|_| found.next().is_none())
}

/// The first is for people; a pattern of a profile can fit any of them.
fn names_of(one: &Plugged) -> Vec<String> {
    let product = one.product.iter().cloned();
    let all = product.chain(one.hardware_ids.iter().cloned());
    all.chain([one.path.clone()]).collect()
}

fn path_of(marked: &Marked) -> Option<String> {
    marked.names.last().cloned()
}

/// Two of one model get a number behind the name that people see. The name
/// without it still fits both.
fn name_apart(marked: &mut [Marked]) {
    let first = |m: &Marked| m.names.first().cloned().unwrap_or_default();
    let names: Vec<String> = marked.iter().map(first).collect();
    for one in marked {
        let name = first(one);
        if names.iter().filter(|n| **n == name).count() > 1 {
            one.names.insert(0, format!("{name} ({:04X})", one.number));
        }
    }
}

/// There is no driver.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoDriver;

impl Drivers for NoDriver {
    fn theirs(&self) -> Theirs {
        Theirs::NotThere
    }

    fn ours(&self) -> Vec<(u32, String)> {
        Vec::new()
    }

    fn plugged(&self) -> Vec<Plugged> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests;
