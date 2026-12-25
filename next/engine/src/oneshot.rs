//! One-shot modifiers: tapped, they wait for the next key.

use crate::keys::{Did, KeyEvent, Latch, Switch};
use crate::step::Step;
use crate::{Action, Decision, Ended, Key, Micros, Observer, Ordinary, RuleId};

impl<O: Observer> Step<'_, O> {
    /// `timeout` and `limit` of a one-shot rule.
    pub fn once_times(&self, rule: Option<RuleId>) -> (Micros, Micros) {
        match self.action_of(rule) {
            Some(Action::Once { timeout, limit, .. }) => (timeout, limit),
            _ => (0, Micros::MAX),
        }
    }

    pub fn latch(&mut self, event: KeyEvent, timeout: Micros, modifier: Key, turn: u32) {
        let latches = &mut self.keys().latches;
        let at = latches.partition_point(|l| l.turn < turn);
        latches.insert(
            at,
            Latch {
                switch: event.switch,
                modifier,
                since: event.at,
                timeout,
                turn,
                outlasts: false,
            },
        );
        self.note(Decision::Latched { modifier });
    }

    /// The latch `switch` made, if any, which is nobody's from now on.
    pub fn take_latch(&mut self, switch: Switch) -> Option<Latch> {
        let latches = &mut self.keys().latches;
        let at = latches.iter().position(|l| l.switch == switch)?;
        Some(latches.remove(at))
    }

    /// The key that made `latch` is pressed again and does `action`. If that
    /// is the same modifier, the key takes it over: `true`.
    pub fn goes_on(&mut self, latch: Latch, action: Option<&Action>) -> bool {
        let modifier = latch.modifier;
        let same = matches!(action, Some(Action::Once { modifier: m, .. }) if *m == modifier);
        if same {
            let ended = Ended::PressedAgain;
            let key = latch.switch.key;
            self.note(Decision::Unlatched {
                key,
                modifier,
                ended,
            });
        } else {
            self.unlatch(latch, Ended::Cancelled);
        }
        same
    }

    /// Ends `latch`; told for the keyboard that made it.
    pub fn unlatch(&mut self, latch: Latch, ended: Ended) {
        let device = core::mem::replace(&mut self.device, latch.switch.device);
        self.note(Decision::Unlatched {
            key: latch.switch.key,
            modifier: latch.modifier,
            ended,
        });
        self.send(latch.modifier, false);
        self.device = device;
    }

    /// Something was typed: latched modifiers have done their job, held ones
    /// are ordinary modifiers from now on. Modifiers are held for the computer,
    /// so this is true for those of every keyboard.
    pub fn use_one_shots(&mut self) {
        let typing = self.device;
        for down in &mut self.keys().down {
            if let Did::Once { used, .. } = &mut down.did {
                if down.switch.device == typing {
                    *used = Some(Ordinary::Used);
                } else if *used != Some(Ordinary::Used) {
                    *used = Some(Ordinary::UsedElsewhere);
                }
            }
        }
        for latch in core::mem::take(&mut self.keys().latches) {
            self.unlatch(latch, Ended::Used);
        }
    }
}
