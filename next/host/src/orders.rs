//! What other threads ask of the key loop.
//!
//! The loop only takes finished things and answers without waiting: files,
//! sockets and scripts are the business of the thread that asks.

use std::ffi::OsStr;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};

use keyrx_engine::Micros;
use keyrx_journal::{InputMethod, Recording};

use crate::load::Loaded;
use crate::os::Waker;
pub use crate::protocol::Changed;
use crate::protocol::{Device, Ended, Reason, Refused, Status};
use crate::session::Presence;

/// A profile ready to be used.
#[derive(Clone)]
pub struct Profile {
    pub name: String,
    pub loaded: Loaded,
}

/// What the loop saw before the file was read. The revision also catches
/// changes that were undone while reading, like a trial that ended.
#[derive(PartialEq, Eq)]
pub struct ReloadGuard {
    revision: u64,
    pub(crate) recovery: Option<u64>,
    pub(crate) expected: Option<String>,
    pub(crate) loaded_ms: Option<u64>,
    source: ReloadSource,
}

#[derive(PartialEq, Eq)]
enum ReloadSource {
    First,
    Path(String),
    Backup(String),
}

impl ReloadGuard {
    pub(crate) fn new(
        revision: u64,
        recovery: Option<u64>,
        live: Option<&Profile>,
    ) -> Option<Self> {
        let source = match live {
            None => ReloadSource::First,
            Some(p) if p.loaded.from_backup => ReloadSource::Backup(p.loaded.source_file.clone()?),
            Some(p) => ReloadSource::Path(p.loaded.path.clone()),
        };
        Some(Self {
            revision,
            recovery,
            expected: live.map(|p| p.name.clone()),
            loaded_ms: live.map(|p| p.loaded.loaded_ms),
            source,
        })
    }

    // A second file with the same stem can change the displayed name.
    pub(crate) fn allows(&self, path: &str) -> bool {
        match &self.source {
            ReloadSource::First => true,
            ReloadSource::Path(live) => live == path,
            ReloadSource::Backup(file) => Path::new(path).file_name() == Some(OsStr::new(file)),
        }
    }
}

/// What was typed under one set of rules.
#[derive(Clone)]
pub struct Stretch {
    /// Every key by its name. Times count from its first event.
    pub recording: Recording,
    /// The rules; `None`: there were none.
    pub profile: Option<Profile>,
    /// The time of its first event on the clock of the computer.
    pub began: Micros,
    /// How far time had come since then when it was taken, or when the rules
    /// changed.
    pub until: Micros,
}

/// The latest typing.
#[derive(Clone)]
pub struct Recorded {
    /// Under other rules, oldest first, and how those ended.
    pub before: Vec<(Stretch, Changed)>,
    /// Under the rules that are in use.
    pub now: Stretch,
}

/// News of a trial for the program that asked for it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrialNews {
    Began { seconds: f64 },
    Ended(Ended),
}

pub type TellTrial = Box<dyn Fn(TrialNews) + Send>;

/// News for the program that asked to record.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RecordNews {
    /// The keys have to be held now. `notice`: keyrx itself says on the screen
    /// what that means.
    Waits {
        notice: bool,
    },
    /// It ends by itself after this time.
    Began {
        seconds: f64,
    },
    Refused(Refused),
    /// It had begun.
    Ended(Refused),
}

/// Who asks to record.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Asker {
    pub owner: Owner,
    /// As the notice on the screen names it.
    pub program: String,
    /// The language of the notice.
    pub japanese: bool,
}

pub type TellRecord = Box<dyn Fn(RecordNews) + Send>;

/// Why nothing can be recorded now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NoRecord {
    /// No keyboard is held.
    NoKeyboard,
    /// A program waits for the confirmation.
    Busy,
    /// Another program records.
    Taken,
    /// Too soon after a question that nobody confirmed.
    Rest {
        seconds: f64,
    },
    Away,
    /// It cannot be known whether the screen is locked.
    Unknown,
}

pub type TellNews = Box<dyn Fn(Status) + Send>;

/// Who asked: a number for each connection.
pub type Owner = u64;

/// What a source says about the program in front.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct InFront {
    /// Empty: no window has the keyboard.
    pub names: Vec<String>,
    /// Why it is not known. Then names do not count.
    pub because: Option<Reason>,
}

pub enum Order {
    Use {
        profile: Profile,
        owner: Owner,
        tell: TellTrial,
    },
    /// Answers the profile that was on trial.
    Keep(Sender<Option<Profile>>),
    BeforeReload(Option<u64>, Sender<Option<ReloadGuard>>),
    /// Answers only with the profile installed by this order.
    Reload(ReloadGuard, Profile, Sender<Option<Profile>>),
    /// Whether there was a trial.
    Back(Sender<bool>),
    /// The connection is closed.
    Gone(Owner),
    Pause,
    Resume,
    /// Whether somebody is being asked to confirm it now.
    Record {
        asker: Asker,
        tell: TellRecord,
        reply: Sender<Result<(), NoRecord>>,
    },
    RecordOff,
    /// Whether the notice with this number is on the screen.
    Noticed(u64, bool),
    /// Keys as they are printed, or not any more.
    PlainKeys(bool, Owner),
    /// Ask for plain keys while the inspected profile is still running.
    TryKeys {
        expected: String,
        loaded_ms: u64,
        owner: Owner,
        reply: Sender<bool>,
    },
    /// The application in front. An error names the program that says it
    /// already.
    App {
        now: InFront,
        owner: Owner,
        /// Who says it, for the eyes of the user.
        program: String,
        reply: Sender<Result<(), String>>,
    },
    /// Tells of the status now and after every change.
    News {
        owner: Owner,
        tell: TellNews,
    },
    /// The profile whose rules are running.
    Running(Sender<Option<Profile>>),
    /// The loaded profile, even while the keyboards are left alone.
    Inspect(Sender<Option<Profile>>),
    Session(Presence),
    /// The programs that change keys, too, and run now, by the names people know.
    OtherRemappers(Vec<String>),
    /// `None` if this connection records nothing.
    Take(Owner, Sender<Option<Recorded>>),
    InputMethod(InputMethod),
    Locked,
    Status(Sender<Status>),
    Devices(Sender<Vec<Device>>),
    Stop,
}

/// Gives orders to the loop and wakes it.
#[derive(Clone)]
pub struct Desk {
    orders: Sender<Order>,
    wake: Waker,
}

impl Desk {
    #[must_use]
    pub fn new(wake: Waker) -> (Self, Receiver<Order>) {
        let (orders, taken) = std::sync::mpsc::channel();
        (Self { orders, wake }, taken)
    }

    /// `false` if the loop has ended.
    pub fn give(&self, order: Order) -> bool {
        let given = self.orders.send(order).is_ok();
        (self.wake)();
        given
    }
}
