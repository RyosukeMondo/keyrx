//! What other threads ask of the loop.

use std::sync::mpsc::Sender;

use crate::beat::Beat;
use crate::orders::{Order, Owner, Profile, ReloadGuard};
use crate::os::{Os, OsError};
use crate::protocol::{Changed, Ended, Mode, Presence, Refused};

use super::Service;

/// Whoever asked may be gone when the answer comes.
fn answer<T>(reply: Sender<T>, value: T) {
    let _ = reply.send(value);
}

impl<O: Os, B: Beat> Service<O, B> {
    pub(super) fn order(&mut self, order: Order) -> Result<(), OsError> {
        match order {
            Order::Use {
                profile,
                owner,
                tell,
            } => self.try_out(profile, owner, tell)?,
            Order::Keep(reply) => answer(reply, self.keep()),
            Order::BeforeReload(stop, reply) => answer(reply, self.reload_guard(stop)),
            Order::Reload(guard, profile, reply) => answer(reply, self.reload(&guard, profile)?),
            Order::Back(reply) => {
                answer(reply, self.trial.is_some());
                self.go_back(Ended::Asked)?;
            }
            Order::Gone(owner) => self.gone(owner)?,
            Order::Pause => self.pause()?,
            Order::Resume => self.resume(),
            Order::Record { asker, tell, reply } => answer(reply, self.ask_to_record(asker, tell)),
            Order::Noticed(number, shown) if self.notices.is_latest(number) => {
                self.noticed(shown);
            }
            Order::Noticed(..) => {}
            Order::RecordOff => self.stop_recording(Refused::Asked)?,
            Order::PlainKeys(on, owner) => self.plain_keys(on, owner)?,
            Order::TryKeys {
                expected,
                loaded_ms,
                owner,
                reply,
            } => self.try_keys(&expected, loaded_ms, owner, reply)?,
            Order::App {
                now,
                owner,
                program,
                reply,
            } => answer(reply, self.say_in_front(now, owner, program)),
            Order::Take(owner, reply) => {
                let its = self.recording.as_ref().is_some_and(|r| r.owner == owner);
                answer(reply, its.then(|| self.remap.recorded()).flatten());
            }
            Order::InputMethod(new) => self.remap.set_input_method(new)?,
            Order::Session(session) => self.set_session(session)?,
            Order::OtherRemappers(now) => self.others_changed(now)?,
            Order::Locked => self.stop_recording(Refused::Away)?,
            Order::Status(reply) => answer(reply, self.status()),
            Order::News { owner, tell } => self.listen(owner, tell),
            Order::Running(reply) => {
                let on = self.mode() == Mode::Remapping;
                answer(reply, self.profile.clone().filter(|_| on));
            }
            Order::Inspect(reply) => answer(reply, self.profile.clone()),
            Order::Devices(reply) => answer(reply, self.remap.devices(&self.choice)),
            Order::Stop => {}
        }
        Ok(())
    }

    pub(super) fn recovery(&self) -> Option<u64> {
        (self.block.is_some()
            && self.trial.is_none()
            && self.plain.is_empty()
            && self.session == Presence::Present
            && !self.others.stands_by())
        .then_some(self.revision)
    }

    fn reload_guard(&self, recovery: Option<u64>) -> Option<ReloadGuard> {
        let allowed = match recovery {
            Some(_) => recovery == self.recovery(),
            None => matches!(self.mode(), Mode::Remapping | Mode::NoProfile),
        };
        if !allowed || self.trial.is_some() {
            return None;
        }
        ReloadGuard::new(self.revision, recovery, self.profile.as_ref())
    }

    fn reload(&mut self, guard: &ReloadGuard, new: Profile) -> Result<Option<Profile>, OsError> {
        let unchanged = self.reload_guard(guard.recovery).as_ref() == Some(guard);
        if !unchanged || !guard.allows(&new.loaded.path) {
            return Ok(None);
        }
        // Record the same rule change as a trial kept at once. No other
        // connection can replace, keep or cancel it.
        if guard.recovery.is_some() {
            // Do not override another remapper as an unconditional resume would.
            self.decided(None);
            self.why_blocked.clear();
            self.remap.claim_again();
        }
        self.install(new);
        self.use_rules(Changed::TrialBegan)?;
        self.notes.clear();
        Ok(self.profile.clone())
    }

    /// Whatever a connection had begun ends with it.
    fn gone(&mut self, owner: Owner) -> Result<(), OsError> {
        self.news.retain(|(listener, _)| *listener != owner);
        if self.recording.as_ref().is_some_and(|r| r.owner == owner) {
            self.stop_recording(Refused::Asked)?;
        }
        if self.confirm.as_ref().is_some_and(|c| c.owner == owner) {
            self.refuse(Refused::Asked)?;
        }
        self.in_front_gone(owner);
        self.plain_keys(false, owner)?;
        if self.trial.as_ref().is_some_and(|t| t.owner == owner) {
            self.go_back(Ended::ClientGone)?;
        }
        Ok(())
    }

    /// One program that changes keys is enough: two would take them from each
    /// other. It is never ended from here.
    fn others_changed(&mut self, now: Vec<String>) -> Result<(), OsError> {
        let before = self.mode();
        self.others.running = now;
        if self.mode() == before {
            return Ok(());
        }
        self.rules_or_mode_changed();
        if self.mode() == Mode::StandingBy {
            self.stop_recording(Refused::Stopped)?;
            self.remap.let_go_of_all()?;
        }
        Ok(())
    }

    fn try_keys(
        &mut self,
        expected: &str,
        loaded_ms: u64,
        owner: Owner,
        reply: Sender<bool>,
    ) -> Result<(), OsError> {
        let same = self
            .profile
            .as_ref()
            .is_some_and(|p| p.name == expected && p.loaded.loaded_ms == loaded_ms);
        // The existing owner may renew only while still holding plain keys
        // for the identical profile generation.
        let renew = self.mode() == Mode::PlainKeys && self.plain.contains(&owner);
        if !same
            || self.session != Presence::Present
            || (!renew && self.mode() != Mode::Remapping)
            || self.trial.is_some()
            || self.confirm.is_some()
            || self.recording.is_some()
        {
            answer(reply, false);
            return Ok(());
        }
        if !renew {
            self.plain_keys(true, owner)?;
        }
        if reply.send(true).is_err() {
            // The caller stopped waiting before we could answer.
            self.plain_keys(false, owner)?;
        }
        Ok(())
    }

    fn plain_keys(&mut self, on: bool, owner: Owner) -> Result<(), OsError> {
        let before = self.mode();
        self.plain.retain(|o| *o != owner);
        if on {
            self.plain.push(owner);
        }
        if self.mode() == before {
            return Ok(());
        }
        self.rules_or_mode_changed();
        if self.mode() == Mode::PlainKeys {
            // Before the answer: the next key has to come as it is printed.
            self.refuse(Refused::Stopped)?;
            self.remap.let_go_of_all()?;
        }
        Ok(())
    }
}
