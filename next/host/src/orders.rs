//! What other threads ask of the key loop.
//!
//! The loop only takes finished things and answers without waiting: files,
//! sockets and scripts are the business of the thread that asks.

use std::sync::mpsc::{Receiver, Sender};

use keyrx_journal::{InputMethod, Recording, Reveals};

use crate::load::Loaded;
use crate::os::Waker;
use crate::protocol::{Device, Ended, Refused, Status};
use crate::session::Presence;

/// A profile ready to be used.
#[derive(Clone)]
pub struct Profile {
    pub name: String,
    pub loaded: Loaded,
}

/// News of a trial for the program that asked for it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrialNews {
    Began { seconds: f64 },
    Ended(Ended),
}

pub type TellTrial = Box<dyn Fn(TrialNews) + Send>;

/// News for the program that asked to record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RecordNews {
    /// The keys have to be held now.
    Waits,
    Began,
    Refused(Refused),
}

pub type TellRecord = Box<dyn Fn(RecordNews) + Send>;

/// Why nothing can be recorded now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoRecord {
    /// No keyboard is held.
    NoKeyboard,
    /// Another program waits for the confirmation.
    Busy,
    Away,
    /// It cannot be known whether the screen is locked.
    Unknown,
}

pub type TellNews = Box<dyn Fn(Status) + Send>;

/// Who asked: a number for each connection.
pub type Owner = u64;

pub enum Order {
    Use {
        profile: Profile,
        owner: Owner,
        tell: TellTrial,
    },
    /// Answers the profile that was on trial.
    Keep(Sender<Option<Profile>>),
    /// Whether there was a trial.
    Back(Sender<bool>),
    /// The connection is closed.
    Gone(Owner),
    Pause,
    Resume,
    /// Whether somebody is being asked to confirm it now.
    Record {
        owner: Owner,
        tell: TellRecord,
        reply: Sender<Result<(), NoRecord>>,
    },
    RecordOff,
    /// Keys as they are printed, or not any more.
    PlainKeys(bool, Owner),
    /// The application in front. `false`: another program says that already.
    App(Vec<String>, Owner, Sender<bool>),
    /// Tells of the status now and after every change.
    News {
        owner: Owner,
        tell: TellNews,
    },
    /// The profile whose rules are running.
    Running(Sender<Option<Profile>>),
    Session(Presence),
    /// The programs that change keys, too, and run now, by the names people know.
    OtherRemappers(Vec<String>),
    /// The recording and the profile it was made with; `None` if there is none.
    Take(Reveals, Sender<Option<(Recording, Loaded)>>),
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
