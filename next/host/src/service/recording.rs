//! When the latest typing is kept, and who has to agree to it.

use keyrx_engine::{Key, Micros};

use crate::beat::Beat;
use crate::confirm::{Confirm, Outcome, Verdict};
use crate::orders::{NoRecord, Owner, RecordNews, TellRecord};
use crate::os::{KeyboardId, Os, OsError, Signal};
use crate::protocol::{Mode, Refused};
use crate::session::Presence;

use super::Service;

impl<O: Os, B: Beat> Service<O, B> {
    pub(super) fn ask_to_record(&mut self, owner: Owner, tell: TellRecord) -> Result<(), NoRecord> {
        if self.remap.is_recording() {
            tell(RecordNews::Began);
            return Ok(());
        }
        if self.mode() != Mode::Remapping || self.remap.held() == 0 {
            return Err(NoRecord::NoKeyboard);
        }
        match self.session {
            Presence::Present => {}
            _ if self.record_without_session => {}
            Presence::Away => return Err(NoRecord::Away),
            Presence::Unknown => return Err(NoRecord::Unknown),
        }
        if self.confirm.is_some() {
            return Err(NoRecord::Busy);
        }
        self.confirm = Some(Confirm::new(self.remap.os.now(), owner, tell));
        Ok(())
    }

    pub(super) fn set_session(&mut self, session: Presence) -> Result<(), OsError> {
        self.session = session;
        if session == Presence::Present || self.record_without_session {
            return Ok(());
        }
        self.stop_recording(Refused::Away)
    }

    /// Forgets what was recorded and asks nobody to confirm any more.
    pub(super) fn stop_recording(&mut self, why: Refused) -> Result<(), OsError> {
        self.remap.record(false);
        self.refuse(why)
    }

    /// Asks nobody to confirm any more. Keys that were kept for it are typed.
    pub(super) fn refuse(&mut self, why: Refused) -> Result<(), OsError> {
        let Some(mut confirm) = self.confirm.take() else {
            return Ok(());
        };
        let kept = confirm.give();
        confirm.refuse(why);
        self.type_kept(self.remap.os.now(), kept)
    }

    /// Whether this key must not be typed now.
    pub(super) fn belongs_to_confirming(
        &mut self,
        at: Micros,
        id: KeyboardId,
        key: Key,
        press: bool,
    ) -> Result<bool, OsError> {
        // The loop can be late: what was due before this key comes first.
        self.confirm_time(at)?;
        let before = self.swallow.len();
        self.swallow.retain(|s| *s != (id, key));
        if self.swallow.len() < before && !press {
            return Ok(true);
        }
        let alone = !self.remap.any_down();
        let Some(confirm) = &mut self.confirm else {
            return Ok(false);
        };
        match confirm.see(at, id, key, press, alone) {
            Verdict::Keep => Ok(true),
            Verdict::Pass(kept) => {
                self.type_kept(at, kept)?;
                Ok(false)
            }
        }
    }

    pub(super) fn confirm_time(&mut self, now: Micros) -> Result<(), OsError> {
        let Some(confirm) = &mut self.confirm else {
            return Ok(());
        };
        match confirm.time(now) {
            Outcome::Waits => Ok(()),
            Outcome::Pass(kept) => self.type_kept(now, kept),
            Outcome::TimeUp(kept) => {
                self.type_kept(now, kept)?;
                self.refuse(Refused::Time)
            }
            Outcome::Confirmed(keys) => {
                self.swallow = keys;
                self.remap.record(true);
                if let Some(confirm) = self.confirm.take() {
                    confirm.began();
                }
                Ok(())
            }
        }
    }

    fn type_kept(&mut self, at: Micros, kept: Vec<(KeyboardId, Key)>) -> Result<(), OsError> {
        for (id, key) in kept {
            let press = true;
            self.remap.input(at, id, Signal::Key { key, press })?;
        }
        Ok(())
    }
}
