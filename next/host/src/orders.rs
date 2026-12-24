//! What other threads ask of the key loop.
//!
//! The loop only takes finished things and answers without waiting: files,
//! sockets and scripts are the business of the thread that asks.

use std::sync::mpsc::{Receiver, Sender};

use keyrx_journal::{InputMethod, Recording, Reveals};

use crate::load::Loaded;
use crate::os::Waker;
use crate::protocol::{Device, Ended, Status};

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
    /// Plain keys for this connection, or no longer.
    PlainKeys(Owner, bool),
    /// Whether it records now.
    Record(bool, Sender<bool>),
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
