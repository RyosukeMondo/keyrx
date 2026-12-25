//! What other threads ask of the loop.

use crate::beat::Beat;
use crate::orders::{Order, Owner};
use crate::os::{Os, OsError};
use crate::protocol::{Ended, Mode, Refused};
use crate::trial::Block;

use super::Service;

impl<O: Os, B: Beat> Service<O, B> {
    /// Whoever asked may be gone when the answer comes, so nobody checks
    /// whether it arrived.
    pub(super) fn order(&mut self, order: Order) -> Result<(), OsError> {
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
            Order::Gone(owner) => self.gone(owner)?,
            Order::Pause => self.block(Block::Paused)?,
            Order::Resume => self.resume(),
            Order::Record { asker, tell, reply } => {
                let _ = reply.send(self.ask_to_record(asker, tell));
            }
            Order::Noticed(number, shown) if self.notices.is_latest(number) => {
                self.noticed(shown);
            }
            Order::Noticed(..) => {}
            Order::RecordOff => self.stop_recording(Refused::Asked)?,
            Order::PlainKeys(on, owner) => self.plain_keys(on, owner)?,
            Order::App(names, owner, reply) => {
                let mine = *self.app.get_or_insert(owner) == owner;
                let _ = reply.send(mine);
                if mine {
                    self.remap.set_app(names)?;
                }
            }
            Order::Take(owner, reveals, reply) => {
                let its = self.recording.as_ref().is_some_and(|r| r.owner == owner);
                let recording = its.then(|| self.remap.recorded(reveals)).flatten();
                let profile = self.profile.as_ref().map(|p| p.loaded.clone());
                let _ = reply.send(recording.zip(profile));
            }
            Order::InputMethod(new) => self.remap.set_input_method(new)?,
            Order::Session(session) => self.set_session(session)?,
            Order::OtherRemappers(now) => self.others_changed(now)?,
            Order::Locked => self.stop_recording(Refused::Away)?,
            Order::Status(reply) => {
                let _ = reply.send(self.status());
            }
            Order::News { owner, tell } => {
                self.listen(owner, tell);
            }
            Order::Running(reply) => {
                let on = self.mode() == Mode::Remapping;
                let _ = reply.send(self.profile.clone().filter(|_| on));
            }
            Order::Devices(reply) => {
                let _ = reply.send(self.remap.devices(&self.choice));
            }
            Order::Stop => {}
        }
        Ok(())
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
        if self.app == Some(owner) {
            self.app = None;
            self.remap.set_app(Vec::new())?;
        }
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
        self.look_again = true;
        if self.mode() == Mode::StandingBy {
            self.stop_recording(Refused::Stopped)?;
            self.remap.let_go_of_all()?;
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
        self.look_again = true;
        if self.mode() == Mode::PlainKeys {
            // Before the answer: the next key has to come as it is printed.
            self.refuse(Refused::Stopped)?;
            self.remap.let_go_of_all()?;
        }
        Ok(())
    }
}
