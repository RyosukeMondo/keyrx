//! What the loop says about itself.

use crate::beat::Beat;
use crate::orders::{Owner, TellNews};
use crate::os::Os;
use crate::protocol::{Mode, Reason, Running, Status};
use crate::trial::{Block, Trial};

use super::{seconds, Service};

impl<O: Os, B: Beat> Service<O, B> {
    pub(super) fn mode(&self) -> Mode {
        match self.block {
            Some(Block::Crashes) => Mode::PassThrough,
            Some(Block::Emergency | Block::KeysLost) => Mode::Emergency,
            Some(Block::Paused) => Mode::Paused,
            None if self.profile.is_none() => Mode::NoProfile,
            None if self.others.stands_by() => Mode::StandingBy,
            None if !self.plain.is_empty() => Mode::PlainKeys,
            None => Mode::Remapping,
        }
    }

    pub(super) fn status(&self) -> Status {
        let now = self.remap.os.now();
        let left = |until: u64| seconds(until.saturating_sub(now));
        let trial = self.trial.as_ref().map(|t: &Trial| left(t.until));
        let reasons = self.notes();
        Status {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            mode: self.mode(),
            recovery: self.recovery(),
            profile: self.profile.as_ref().map(|p| p.name.clone()),
            running: self.rules_of(Mode::Remapping),
            returns: self.rules_of(Mode::PlainKeys),
            trial_seconds_left: trial,
            keyboards_held: self.remap.held(),
            keyboards: self.remap.devices(&self.choice),
            layers_on: self.remap.layers_on(),
            recording: self.remap.is_recording(),
            recording_for: self.recording.as_ref().map(|r| r.program.clone()),
            recording_seconds_left: self.recording.as_ref().map(|r| left(r.until)),
            recording_notice: self.noticed,
            in_front_from: self.in_front.program().map(str::to_owned),
            record_seconds_left: self.confirm.as_ref().map(|c| left(c.until)),
            session: self.session,
            crashes_in_a_row: self.crashes,
            other_remappers: self.others.running.clone(),
            stuck_keys: self.stuck_keys(),
            rules_off: self.rules_off.clone(),
            app_rules_off: self.app_rules_off(),
            keys_hidden_by: self.remap.os.hidden_by(),
            notes: reasons.iter().map(Reason::to_string).collect(),
            reasons,
        }
    }

    /// The rules, if this is the mode now.
    fn rules_of(&self, mode: Mode) -> Option<Running> {
        let profile = self.profile.as_ref();
        let profile = profile.filter(|_| self.mode() == mode)?;
        let blocks = profile.loaded.keymap.blocks.iter();
        Some(Running {
            profile: profile.name.clone(),
            form: profile.loaded.form.clone(),
            on_trial: self.trial.is_some(),
            rules: blocks.map(|b| b.rules().len()).sum(),
            fingerprint: profile.loaded.fingerprint.clone(),
        })
    }

    fn stuck_keys(&self) -> Vec<String> {
        let keys = self.remap.os.stuck();
        let names = keys.into_iter().filter_map(keyrx_engine::Key::name);
        names.map(str::to_owned).collect()
    }

    fn notes(&self) -> Vec<Reason> {
        let mut notes = self.notes.clone();
        notes.extend(self.why_blocked.iter().cloned());
        notes.extend(match self.block {
            Some(Block::Emergency) => Some(Reason::EmergencyKeys),
            Some(Block::KeysLost) => Some(Reason::KeysLost),
            _ => None,
        });
        notes.extend(self.others.note());
        notes.extend(self.rules_off.iter().map(|off| Reason::RulesOff {
            pattern: off.pattern.clone(),
            rules: off.rules,
            places: off.places.clone(),
            because: Box::new(off.reason.clone()),
        }));
        notes.extend(self.app_rules_off().map(|off| Reason::ProgramUnknown {
            rules: off.rules,
            places: off.places,
            because: Box::new(off.reason),
        }));
        notes.extend(self.remap.os.notes());
        notes
    }

    pub(super) fn listen(&mut self, owner: Owner, tell: TellNews) {
        let status = self.status();
        // The others know already what they were told last.
        self.told.get_or_insert(lasting(&status));
        tell(status);
        self.news.push((owner, tell));
    }

    /// Tells the listeners what changed.
    pub(super) fn tell_news(&mut self) {
        if self.news.is_empty() {
            self.told = None;
            return;
        }
        let status = self.status();
        let lasting = lasting(&status);
        if self.told.as_ref() != Some(&lasting) {
            for (_, tell) in &self.news {
                tell(status.clone());
            }
            self.told = Some(lasting);
        }
    }
}

/// Without what changes with every key or by itself.
fn lasting(status: &Status) -> Status {
    let mut lasting = status.clone();
    lasting.layers_on.clear();
    lasting.trial_seconds_left = status.trial_seconds_left.map(|_| 0.0);
    lasting.recording_seconds_left = status.recording_seconds_left.map(|_| 0.0);
    lasting.record_seconds_left = status.record_seconds_left.map(|_| 0.0);
    lasting
}
