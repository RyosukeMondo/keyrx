//! The loop that handles keys.

use std::sync::mpsc::Receiver;

use keyrx_engine::{Key, Micros};

use crate::beat::Beat;
use crate::choice::Choice;
use crate::emergency::Emergency;
use crate::orders::{Order, Owner, Profile, TellTrial, TrialNews};
use crate::os::{Event, KeyboardId, Os, OsError, Signal};
use crate::protocol::{Ended, Mode, Status};
use crate::remap::Remap;
use crate::trial::{Block, Trial};

const PAUSE: Key = Key(0x209);

/// How a service begins.
pub struct Setup {
    pub choice: Choice,
    /// The profile that was kept last.
    pub profile: Option<Profile>,
    /// How long a new profile stays without being kept.
    pub trial: Micros,
    /// How often in a row it crashed before.
    pub crashes: u32,
    /// Crashed too often: touch no keyboard.
    pub pass_through: bool,
    /// Things the user should know.
    pub notes: Vec<String>,
}

/// Why the loop ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Stopped,
    /// Nobody would notice any more if it froze, so it does not go on.
    WatchdogGone,
}

pub struct Service<O, B> {
    remap: Remap<O>,
    beat: B,
    orders: Receiver<Order>,
    choice: Choice,
    profile: Option<Profile>,
    block: Option<Block>,
    /// Connections that asked for plain keys and are still there.
    plain: Vec<Owner>,
    trial: Option<Trial>,
    trial_time: Micros,
    emergency: Emergency,
    crashes: u32,
    notes: Vec<String>,
    /// A key was handled.
    used: bool,
    /// Which keyboards to hold has to be looked at again.
    look_again: bool,
    events: Vec<Event>,
}

impl<O: Os, B: Beat> Service<O, B> {
    /// # Errors
    ///
    /// When the system refuses the first signals.
    pub fn new(os: O, beat: B, orders: Receiver<Order>, setup: Setup) -> Result<Self, OsError> {
        let mut service = Self {
            remap: Remap::new(os),
            beat,
            orders,
            choice: setup.choice,
            profile: setup.profile,
            block: setup.pass_through.then_some(Block::Crashes),
            plain: Vec::new(),
            trial: None,
            trial_time: setup.trial,
            emergency: Emergency::default(),
            crashes: setup.crashes,
            notes: setup.notes,
            used: false,
            look_again: true,
            events: Vec::new(),
        };
        service.use_keymap()?;
        Ok(service)
    }

    /// Runs until it is stopped. Whatever ends it, all keyboards are given
    /// back and no key stays down.
    ///
    /// # Errors
    ///
    /// When the system fails, so that keys cannot be read or sent any more.
    pub fn run(&mut self) -> Result<End, OsError> {
        let end = loop {
            match self.turn() {
                Ok(None) => {}
                Ok(Some(end)) => break Ok(end),
                Err(error) => break Err(error),
            }
        };
        self.end_trial(Ended::Stopped);
        self.remap.record(false);
        let released = self.remap.let_go_of_all();
        end.and_then(|end| released.map(|()| end))
    }

    /// One round: orders, then keyboards, then time.
    ///
    /// # Errors
    ///
    /// When the system fails.
    pub fn turn(&mut self) -> Result<Option<End>, OsError> {
        let now = self.remap.os.now();
        if !self.beat.beat(now, self.used) {
            return Ok(Some(End::WatchdogGone));
        }
        while let Ok(order) = self.orders.try_recv() {
            if matches!(order, Order::Stop) {
                return Ok(Some(End::Stopped));
            }
            self.order(order)?;
        }
        if self.look_again || self.remap.retry_is_due(now) {
            self.look_again = false;
            let on = self.mode() == Mode::Remapping;
            self.remap.sync(on.then_some(&self.choice))?;
            self.emergency.forget_unless(|id| self.remap.is_held(id));
        }
        let mut events = std::mem::take(&mut self.events);
        let until = self.next_wake();
        let now = self.remap.os.wait(Some(until), &mut events)?;
        for event in events.drain(..) {
            self.event(event)?;
        }
        self.events = events;
        self.time(now)?;
        Ok(None)
    }

    /// The latest moment it has to wake up without a reason from outside.
    #[must_use]
    pub fn next_wake(&self) -> Micros {
        let trial = self.trial.as_ref().map(|t| t.until);
        let due = [self.remap.deadline(), self.emergency.deadline(), trial];
        let due = due.into_iter().flatten().min().unwrap_or(Micros::MAX);
        due.min(self.beat.next())
    }

    fn time(&mut self, now: Micros) -> Result<(), OsError> {
        self.remap.advance(now)?;
        if self.emergency.deadline().is_some_and(|due| due <= now) {
            self.emergency()?;
        }
        if self.trial.as_ref().is_some_and(|t| t.until <= now) {
            self.go_back(Ended::Time)?;
        }
        Ok(())
    }

    fn event(&mut self, event: Event) -> Result<(), OsError> {
        match event {
            Event::Input {
                at,
                keyboard,
                signal,
            } => self.input(at, keyboard, signal),
            Event::KeyboardsChanged | Event::Ready(_) => {
                self.look_again = true;
                Ok(())
            }
            Event::Unplugged { at, keyboard } => {
                self.look_again = true;
                self.remap.unplugged(at, keyboard)
            }
        }
    }

    fn input(&mut self, at: Micros, id: KeyboardId, signal: Signal) -> Result<(), OsError> {
        if !self.remap.is_held(id) {
            return Ok(());
        }
        self.used = true;
        match signal {
            Signal::Key { key, press } => {
                if self.emergency.see(at, id, key, press) {
                    return self.emergency();
                }
                if key == PAUSE && press {
                    self.remap.record(false);
                }
            }
            Signal::Unnamed { .. } | Signal::Motion { .. } => self.emergency.see_other(),
        }
        self.remap.input(at, id, signal)
    }

    /// The plain keyboard comes back at once, and a profile on trial goes.
    fn emergency(&mut self) -> Result<(), OsError> {
        let released = self.block(Block::Emergency);
        self.go_back(Ended::Emergency)?;
        self.block = Some(Block::Emergency);
        released
    }

    fn block(&mut self, why: Block) -> Result<(), OsError> {
        self.block = Some(why);
        self.let_go()
    }

    /// Gives all keyboards back; what was recorded is forgotten.
    fn let_go(&mut self) -> Result<(), OsError> {
        self.emergency = Emergency::default();
        self.remap.record(false);
        self.look_again = true;
        self.remap.let_go_of_all()
    }

    /// The profile changed: its rules apply from now on.
    fn use_keymap(&mut self) -> Result<(), OsError> {
        self.look_again = true;
        let keymap = self.profile.as_ref().map(|p| p.loaded.keymap.clone());
        self.remap.set_keymap(keymap.unwrap_or_default())
    }

    fn try_out(&mut self, new: Profile, owner: Owner, tell: TellTrial) -> Result<(), OsError> {
        let old = self.end_trial(Ended::Replaced);
        let (before, block_before) = match old {
            Some(old) => (old.before, old.block_before),
            None => (self.profile.take(), self.block),
        };
        self.profile = Some(new);
        self.resume();
        tell(TrialNews::Began {
            seconds: seconds(self.trial_time),
        });
        self.trial = Some(Trial {
            before,
            block_before,
            owner,
            until: self.remap.os.now().saturating_add(self.trial_time),
            tell,
        });
        self.use_keymap()
    }

    fn end_trial(&mut self, how: Ended) -> Option<Trial> {
        let trial = self.trial.take()?;
        (trial.tell)(TrialNews::Ended(how));
        Some(trial)
    }

    /// Ends the trial, if there is one, with the profile from before.
    fn go_back(&mut self, how: Ended) -> Result<(), OsError> {
        let Some(trial) = self.end_trial(how) else {
            return Ok(());
        };
        self.profile = trial.before;
        self.block = self.block.or(trial.block_before);
        self.use_keymap()
    }

    fn keep(&mut self) -> Option<Profile> {
        self.end_trial(Ended::Kept)?;
        self.notes.clear();
        self.profile.clone()
    }

    fn resume(&mut self) {
        self.block = None;
        self.plain.clear();
        self.look_again = true;
    }

    fn plain_keys(&mut self, owner: Owner, on: bool) -> Result<(), OsError> {
        self.plain.retain(|&o| o != owner);
        if on {
            self.plain.push(owner);
            return self.let_go();
        }
        self.look_again = true;
        Ok(())
    }

    /// Whoever asked may be gone when the answer comes, so nobody checks
    /// whether it arrived.
    fn order(&mut self, order: Order) -> Result<(), OsError> {
        match order {
            Order::Use {
                profile,
                owner,
                tell,
            } => self.try_out(profile, owner, tell)?,
            Order::Keep(reply) => {
                let _ = reply.send(self.keep());
            }
            Order::Back(reply) => {
                let _ = reply.send(self.trial.is_some());
                self.go_back(Ended::Asked)?;
            }
            Order::Gone(owner) => {
                if self.trial.as_ref().is_some_and(|t| t.owner == owner) {
                    self.go_back(Ended::ClientGone)?;
                }
                self.plain_keys(owner, false)?;
            }
            Order::Pause => self.block(Block::Paused)?,
            Order::Resume => self.resume(),
            Order::PlainKeys(owner, on) => self.plain_keys(owner, on)?,
            Order::Record(on, reply) => {
                self.remap.record(on && self.mode() == Mode::Remapping);
                let _ = reply.send(self.remap.is_recording());
            }
            Order::Take(reveals, reply) => {
                let recording = self.remap.recorded(reveals);
                let profile = self.profile.as_ref().map(|p| p.loaded.clone());
                let _ = reply.send(recording.zip(profile));
            }
            Order::InputMethod(new) => self.remap.set_input_method(new)?,
            Order::Locked => self.remap.record(false),
            Order::Status(reply) => {
                let _ = reply.send(self.status());
            }
            Order::Devices(reply) => {
                let _ = reply.send(self.remap.devices(&self.choice));
            }
            Order::Stop => {}
        }
        Ok(())
    }

    fn mode(&self) -> Mode {
        match self.block {
            Some(Block::Crashes) => Mode::PassThrough,
            Some(Block::Emergency) => Mode::Emergency,
            Some(Block::Paused) => Mode::Paused,
            None if self.profile.is_none() => Mode::NoProfile,
            None if !self.plain.is_empty() => Mode::Paused,
            None => Mode::Remapping,
        }
    }

    fn status(&self) -> Status {
        let now = self.remap.os.now();
        let left = |t: &Trial| seconds(t.until.saturating_sub(now));
        Status {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            mode: self.mode(),
            profile: self.profile.as_ref().map(|p| p.name.clone()),
            trial_seconds_left: self.trial.as_ref().map(left),
            keyboards_held: self.remap.held(),
            layers_on: self.remap.layers_on(),
            recording: self.remap.is_recording(),
            crashes_in_a_row: self.crashes,
            notes: self.notes.clone(),
        }
    }
}

#[allow(clippy::cast_precision_loss)] // microseconds of a few seconds
fn seconds(time: Micros) -> f64 {
    time as f64 / 1e6
}
