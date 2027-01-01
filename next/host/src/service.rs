//! The loop that handles keys.

mod in_front;
mod orders;
mod recording;
mod status;
mod way_out;

use std::sync::mpsc::Receiver;

use keyrx_engine::{Key, Micros};

use crate::beat::{Beat, Sign};
use crate::choice::Choice;
use crate::confirm::{Confirm, Press, Rest};
use crate::emergency::Emergency;
use crate::notice::Notices;
use crate::off::{app_rules, rules_off, AppRules};
use crate::orders::{Order, Owner, Profile, TellNews, TellTrial, TrialNews};
use crate::os::{Event, KeyboardId, Os, OsError, Signal, State};
use crate::others::Others;
use crate::protocol::{Changed, Ended, Mode, Reason, Refused, RulesOff, Status};
use crate::remap::Remap;
use crate::session::Presence;
use crate::trial::{Block, Trial};

use recording::Recording;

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
    /// Touch no keyboard until somebody asks for it.
    pub block: Option<Block>,
    /// Things the user should know.
    pub notes: Vec<Reason>,
    /// Why it is blocked, as long as it is.
    pub why_blocked: Vec<Reason>,
    /// Other programs that change keys.
    pub others: Others,
    /// Record although nobody can say whether the screen is locked.
    pub record_without_session: bool,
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
    last_load_ms: u64,
    revision: u64,
    /// Rules of the profile that cannot apply on this system.
    rules_off: Vec<RulesOff>,
    block: Option<Block>,
    trial: Option<Trial>,
    trial_time: Micros,
    emergency: Emergency,
    crashes: u32,
    notes: Vec<Reason>,
    why_blocked: Vec<Reason>,
    session: Presence,
    others: Others,
    record_without_session: bool,
    /// Somebody asked to record.
    confirm: Option<Confirm>,
    rest: Rest,
    recording: Option<Recording>,
    notices: Notices,
    /// Whether the user is shown that somebody asks to record, or does.
    noticed: Option<bool>,
    /// Keys whose release nobody else sees, because their press confirmed a
    /// recording.
    swallow: Vec<Press>,
    /// Who wants to see keys as they are printed.
    plain: Vec<Owner>,
    in_front: in_front::Source,
    /// Rules of the profile that ask for a program.
    app_rules: Option<AppRules>,
    news: Vec<(Owner, TellNews)>,
    /// What the listeners know.
    told: Option<Status>,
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
            last_load_ms: setup.profile.as_ref().map_or(0, |p| p.loaded.loaded_ms),
            revision: 0,
            profile: setup.profile,
            rules_off: Vec::new(),
            block: setup.block,
            trial: None,
            trial_time: setup.trial,
            emergency: Emergency::default(),
            crashes: setup.crashes,
            notes: setup.notes,
            why_blocked: setup.why_blocked,
            session: Presence::default(),
            others: setup.others,
            record_without_session: setup.record_without_session,
            confirm: None,
            rest: Rest::default(),
            recording: None,
            notices: Notices::default(),
            noticed: None,
            swallow: Vec::new(),
            plain: Vec::new(),
            in_front: in_front::Source::default(),
            app_rules: None,
            news: Vec::new(),
            told: None,
            used: false,
            look_again: true,
            events: Vec::new(),
        };
        // Nothing is recorded yet, so nobody asks how they changed.
        service.use_rules(Changed::TrialBegan)?;
        Ok(service)
    }

    /// Where the user is told of recordings. Without it, nowhere.
    #[must_use]
    pub fn with_notices(mut self, notices: Notices) -> Self {
        self.notices = notices;
        self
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
        if matches!(end, Ok(End::Stopped)) {
            // Giving keyboards back can take longer than the watchdog waits.
            let (now, stopping) = (self.remap.os.now(), true);
            let sign = self.sign();
            self.beat.beat(now, Sign { stopping, ..sign });
        }
        self.end_trial(Ended::Stopped);
        let typed = self.stop_recording(Refused::Stopped);
        let released = typed.and(self.remap.let_go_of_all());
        end.and_then(|end| released.map(|()| end))
    }

    /// One round: orders, then keyboards, then time.
    ///
    /// # Errors
    ///
    /// When the system fails.
    pub fn turn(&mut self) -> Result<Option<End>, OsError> {
        let now = self.remap.os.now();
        if !self.beat.beat(now, self.sign()) {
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
            self.look_at_rules();
            let on = self.mode() == Mode::Remapping;
            self.remap.sync(&self.choice, on)?;
            self.emergency.forget_unless(|id| self.remap.is_held(id));
            self.swallow.retain(|(_, id, _)| self.remap.is_held(*id));
        }
        // Before it sleeps, however long that is.
        self.tell_news();
        let mut events = std::mem::take(&mut self.events);
        let until = self.next_wake();
        let now = self.remap.os.wait(Some(until), &mut events)?;
        for (at, event) in events.iter().copied().enumerate() {
            let rest = if self.was_due_before(event) {
                at
            } else if self.event(event)? {
                at + 1
            } else {
                continue;
            };
            self.emergency(events.get(rest..).unwrap_or_default())?;
            break;
        }
        events.clear();
        self.events = events;
        self.time(now)?;
        Ok(None)
    }

    /// What the next process has to know, should this one crash: a profile on
    /// trial would be gone.
    fn sign(&self) -> Sign {
        let before = self.trial.as_ref().map(|t| t.block_before);
        Sign {
            used: self.used,
            block: before.unwrap_or(self.block),
            ..Sign::default()
        }
    }

    /// The latest moment it has to wake up without a reason from outside.
    #[must_use]
    pub fn next_wake(&self) -> Micros {
        let trial = self.trial.as_ref().map(|t| t.until);
        let confirm = self.confirm.as_ref().map(Confirm::deadline);
        // See `Confirm::kept_since`.
        let kept = self.confirm.as_ref().and_then(Confirm::kept_since);
        let due = [
            self.remap.deadline().filter(|_| kept.is_none()),
            self.recording.as_ref().map(|r| r.until),
            self.emergency.deadline(),
            self.in_front.until(),
            trial,
            confirm,
            // Not before the keys that are older were read.
            (self.in_front.has_news() && kept.is_none()).then_some(0),
        ];
        let due = due.into_iter().flatten().min().unwrap_or(Micros::MAX);
        due.min(self.beat.next())
    }

    fn time(&mut self, now: Micros) -> Result<(), OsError> {
        self.confirm_time(now)?;
        let kept = self.confirm.as_ref().and_then(Confirm::kept_since);
        self.remap.advance(kept.map_or(now, |kept| kept.min(now)))?;
        if kept.is_none() {
            self.in_front_time(now)?;
        }
        if self.recording.as_ref().is_some_and(|r| r.until <= now) {
            self.stop_recording(Refused::Time)?;
        }
        if self.emergency.deadline().is_some_and(|due| due <= now) {
            self.emergency(&[])?;
        }
        if self.trial.as_ref().is_some_and(|t| t.until <= now) {
            self.go_back(Ended::Time)?;
        }
        Ok(())
    }

    /// `true`: the emergency keys were pressed.
    fn event(&mut self, event: Event) -> Result<bool, OsError> {
        match event {
            Event::Input {
                at,
                keyboard,
                signal,
            } => self.input(at, keyboard, signal),
            Event::KeyboardsChanged | Event::Ready(_) => {
                self.look_again = true;
                Ok(false)
            }
            Event::Unplugged { at, keyboard } => {
                self.look_again = true;
                self.remap.unplugged(at, keyboard).map(|()| false)
            }
        }
    }

    fn input(&mut self, at: Micros, id: KeyboardId, signal: Signal) -> Result<bool, OsError> {
        if !self.remap.is_held(id) {
            return Ok(false);
        }
        self.used = true;
        match signal {
            Signal::Key { key, press } => {
                if self.emergency.see(at, id, key, press) {
                    return Ok(true);
                }
                if key == PAUSE && press {
                    self.stop_recording(Refused::Asked)?;
                }
                if self.belongs_to_confirming(at, id, key, press)? {
                    return Ok(false);
                }
            }
            // A key that is stuck, or that something lies on, repeats for ever.
            Signal::Unnamed {
                state: State::Repeat | State::Up,
                ..
            } => {}
            Signal::Unnamed { .. } | Signal::Motion { .. } => {
                self.emergency.see_other();
            }
        }
        self.remap.input(at, id, signal).map(|()| false)
    }

    fn rules_or_mode_changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.look_again = true;
    }

    /// The profile changed: its rules apply from now on.
    fn use_rules(&mut self, how: Changed) -> Result<(), OsError> {
        self.refuse(Refused::Stopped)?;
        self.rules_or_mode_changed();
        self.look_at_rules();
        self.remap.set_rules(self.profile.clone(), how)
    }

    /// Which rules cannot apply depends on the keyboards that are there.
    fn look_at_rules(&mut self) {
        let os = &self.remap.os;
        let off = self.profile.as_ref();
        let off = off.map(|p| rules_off(&p.loaded, |pattern| os.why_off(pattern)));
        self.rules_off = off.unwrap_or_default();
        let loaded = self.profile.as_ref().map(|p| &p.loaded);
        self.app_rules = loaded.and_then(app_rules);
    }

    /// Two reads can finish in the same millisecond. Give each new live
    /// profile a distinct time, even if the clock went back.
    fn install(&mut self, mut new: Profile) {
        let next = self.last_load_ms.saturating_add(1);
        new.loaded.loaded_ms = new.loaded.loaded_ms.max(next);
        self.last_load_ms = new.loaded.loaded_ms;
        self.profile = Some(new);
    }

    fn try_out(&mut self, new: Profile, owner: Owner, tell: TellTrial) -> Result<(), OsError> {
        let old = self.end_trial(Ended::Replaced);
        let (before, block_before) = match old {
            Some(old) => (old.before, old.block_before),
            None => (self.profile.take(), self.block),
        };
        self.install(new);
        self.block = None;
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
        self.use_rules(Changed::TrialBegan)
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
        self.block = trial.block_before;
        self.use_rules(Changed::TrialEnded)
    }

    fn keep(&mut self) -> Option<Profile> {
        self.end_trial(Ended::Kept)?;
        self.notes.clear();
        self.profile.clone()
    }

    fn resume(&mut self) {
        self.others.allow_all();
        self.decided(None);
        self.why_blocked.clear();
        self.remap.claim_again();
    }
}

#[allow(clippy::cast_precision_loss)] // microseconds of a few seconds
fn seconds(time: Micros) -> f64 {
    time as f64 / 1e6
}
