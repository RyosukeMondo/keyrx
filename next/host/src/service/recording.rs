//! When the latest typing is kept, and who has to agree to it.

use keyrx_engine::{Key, Micros};

use crate::beat::Beat;
use crate::confirm::{Confirm, Outcome, Press, Verdict};
use crate::notice::Notice;
use crate::orders::{Asker, NoRecord, Owner, RecordNews, TellRecord};
use crate::os::{KeyboardId, Os, OsError, Signal};
use crate::protocol::{Mode, Refused};
use crate::session::Presence;

use super::{seconds, Service};

/// How long a recording runs. To go on it has to be confirmed again.
const LIMIT: Micros = 600_000_000;

/// The recording that runs, and for whom.
pub(super) struct Recording {
    pub owner: Owner,
    pub program: String,
    pub until: Micros,
    japanese: bool,
    tell: TellRecord,
}

impl<O: Os, B: Beat> Service<O, B> {
    pub(super) fn ask_to_record(&mut self, asker: Asker, tell: TellRecord) -> Result<(), NoRecord> {
        if self.mode() != Mode::Remapping || self.remap.held() == 0 {
            return Err(NoRecord::NoKeyboard);
        }
        match self.session {
            Presence::Present => {}
            _ if self.record_without_session => {}
            Presence::Away => return Err(NoRecord::Away),
            Presence::Unknown => return Err(NoRecord::Unknown),
        }
        let other = |r: &Recording| r.owner != asker.owner;
        if self.recording.as_ref().is_some_and(other) {
            return Err(NoRecord::Taken);
        }
        if self.confirm.is_some() {
            return Err(NoRecord::Busy);
        }
        let now = self.remap.os.now();
        if let Some(left) = self.rest.left(now) {
            let seconds = seconds(left);
            return Err(NoRecord::Rest { seconds });
        }
        self.confirm = Some(Confirm::new(now, asker, tell));
        self.show_notice();
        Ok(())
    }

    /// Says on the screen what goes on now.
    fn show_notice(&mut self) {
        let asks = self.confirm.as_ref().map(|c| Notice::Asks {
            program: &c.program,
            japanese: c.japanese,
        });
        let records = self.recording.as_ref().map(|r| Notice::Records {
            program: &r.program,
            japanese: r.japanese,
        });
        let notice = asks.or(records);
        let nothing = notice.is_none();
        let goes = self.notices.show(notice);
        self.noticed = None;
        if !goes && !nothing {
            self.noticed(false);
        }
    }

    /// Whether the latest notice is on the screen.
    pub(super) fn noticed(&mut self, shown: bool) {
        if let Some(confirm) = &mut self.confirm {
            confirm.say(shown);
        }
        let any = self.confirm.is_some() || self.recording.is_some();
        self.noticed = any.then_some(shown);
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
        self.remap.forget();
        let ended = self.recording.take();
        if let Some(recording) = &ended {
            (recording.tell)(RecordNews::Ended(why));
        }
        // It takes the notice away, too.
        if self.confirm.is_none() && ended.is_some() {
            self.show_notice();
        }
        self.refuse(why)
    }

    /// Asks nobody to confirm any more. Keys that were kept for it are typed.
    pub(super) fn refuse(&mut self, why: Refused) -> Result<(), OsError> {
        let Some(mut confirm) = self.confirm.take() else {
            return Ok(());
        };
        let kept = confirm.give();
        confirm.refuse(why);
        self.rest.refused(self.remap.os.now());
        self.show_notice();
        self.type_kept(kept)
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
        self.swallow.retain(|s| (s.1, s.2) != (id, key));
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
                self.type_kept(kept)?;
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
            Outcome::Pass(kept) => self.type_kept(kept),
            Outcome::TimeUp(kept) => {
                self.type_kept(kept)?;
                self.refuse(Refused::Time)
            }
            Outcome::Confirmed(keys) => {
                self.swallow = keys;
                self.record(now);
                Ok(())
            }
        }
    }

    /// It was confirmed.
    fn record(&mut self, now: Micros) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        if self.recording.is_none() {
            self.remap.record(self.profile.clone());
        }
        self.rest.agreed();
        self.recording = Some(Recording {
            owner: confirm.owner,
            program: confirm.program.clone(),
            until: now.saturating_add(LIMIT),
            japanese: confirm.japanese,
            tell: confirm.began(seconds(LIMIT)),
        });
        self.show_notice();
    }

    /// With the time of the press: a key that is held long enough for its
    /// second meaning has it, although it was kept for a while.
    fn type_kept(&mut self, kept: Vec<Press>) -> Result<(), OsError> {
        for (at, id, key) in kept {
            let press = true;
            self.remap.input(at, id, Signal::Key { key, press })?;
        }
        Ok(())
    }
}
