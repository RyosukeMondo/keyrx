//! Back to the plain keyboard: by the emergency keys, or by a pause.

use crate::beat::Beat;
use crate::emergency::Emergency;
use crate::os::{Event, Os, OsError};
use crate::protocol::{Ended, Refused};
use crate::trial::Block;

use super::Service;

impl<O: Os, B: Beat> Service<O, B> {
    /// Whether Escape had been held long enough before this happened. Asked
    /// before anything is changed: on a busy computer the release is read
    /// before anybody looked at the clock.
    pub(super) fn was_due_before(&self, event: Event) -> bool {
        matches!(event, Event::Input { at, .. } if self.emergency.is_due(at))
    }

    /// The plain keyboard comes back at once, and a profile on trial goes.
    /// `rest` was typed after the emergency keys and is read already: it is
    /// plain, too.
    pub(super) fn emergency(&mut self, rest: &[Event]) -> Result<(), OsError> {
        self.decided(Some(Block::Emergency));
        let typed = self.before_letting_go();
        let released = typed.and(self.remap.let_go_plain(rest));
        self.go_back(Ended::Emergency)?;
        released
    }

    pub(super) fn pause(&mut self) -> Result<(), OsError> {
        self.decided(Some(Block::Paused));
        let typed = self.before_letting_go();
        typed.and(self.remap.let_go_of_all())
    }

    /// The user wants it so from now on, also after a trial that runs, and
    /// after a crash.
    pub(super) fn decided(&mut self, block: Option<Block>) {
        self.rules_or_mode_changed();
        self.block = block;
        if let Some(trial) = &mut self.trial {
            trial.block_before = block;
        }
    }

    fn before_letting_go(&mut self) -> Result<(), OsError> {
        // The watchdog has to know it first. As soon as the keyboards are free
        // the user believes it, and this process can end at any moment. If
        // nobody listens, the next round notices.
        let now = self.remap.os.now();
        self.beat.beat(now, self.sign());
        self.emergency = Emergency::default();
        self.why_blocked.clear();
        self.stop_recording(Refused::Stopped)
    }
}
