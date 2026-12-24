//! Where the new engine behaves differently on purpose.
//!
//! Unlike a [`Known`] defect the old engine is not wrong here in its own terms:
//! the rule changed. `docs/rebuild/22-changed-behaviour.md` says what and why.
//! A stream may differ only from the decision at which a changed rule acts.

use keyrx_engine::{Decision, DeviceId, Ended, Key, Keymap, Ordinary};

use crate::known::{Known, Watch, World};

/// A rule that changed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Changed {
    /// The release of a modifier or layer key waits for a key that was pressed
    /// before it and is not decided.
    ReleaseWaits,
    /// A one-shot modifier whose time ran out stays for a key that was pressed
    /// in time and is not decided.
    OneShotOutlasts,
    /// A key typed on one keyboard uses up a one-shot modifier of another.
    OneShotOfAllKeyboards,
    /// A key waits for an undecided key of another keyboard.
    WaitsForOtherKeyboard,
    /// A one-shot key pressed again holds its modifier until it is released.
    OneShotPressedAgain,
    /// A one-shot key that was held for long leaves nothing latched.
    OneShotHeld,
    /// A tap types its key although another key holds the same output.
    TapSentAgain,
}

/// Why the engines may differ from here on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Cause {
    /// The old engine goes wrong.
    OldDefect(Known),
    /// The new one follows another rule.
    OnPurpose(Changed),
}

/// Follows the decisions about all keyboards.
#[derive(Clone, Debug)]
pub struct Watching {
    pub world: World,
    watches: Vec<Watch>,
    /// Presses that wait for a decision.
    waiting: Vec<(DeviceId, Key)>,
    /// The keyboard whose key is being handled.
    typing: Option<DeviceId>,
}

impl Watching {
    pub fn new(watches: Vec<Watch>, layers: usize) -> Self {
        Self {
            world: World {
                layers: vec![false; layers],
                ..World::default()
            },
            watches,
            waiting: Vec::new(),
            typing: None,
        }
    }

    /// The engine is about to be called again.
    pub fn next_call(&mut self) {
        self.watches.iter_mut().for_each(Watch::next_call);
    }

    /// Follows one decision; why the engines may differ from it on, if so.
    pub fn see(&mut self, keymap: &Keymap, device: DeviceId, decision: Decision) -> Option<Cause> {
        if let Decision::Layer { layer, on } = decision {
            self.world.layer(layer, on);
        }
        let changed = self.changed(device, decision).map(Cause::OnPurpose);
        let watch = self.watches.get_mut(usize::from(device.0))?;
        let known = watch.see(keymap, &self.world, decision);
        changed.or(known.map(Cause::OldDefect))
    }

    fn changed(&mut self, device: DeviceId, decision: Decision) -> Option<Changed> {
        match decision {
            Decision::Waits { key, press, on, .. } => {
                let this = (device, key);
                if press {
                    self.waiting.push(this);
                    return (on != device).then_some(Changed::WaitsForOtherKeyboard);
                }
                let at = self.waiting.iter().position(|w| *w == this);
                match at {
                    Some(at) => drop(self.waiting.remove(at)),
                    None => return Some(Changed::ReleaseWaits),
                }
            }
            Decision::Input { .. } | Decision::Decided { .. } => self.typing = Some(device),
            Decision::Unlatched {
                ended: Ended::Used, ..
            } if self.typing != Some(device) => return Some(Changed::OneShotOfAllKeyboards),
            Decision::NotLatched {
                why: Ordinary::UsedElsewhere,
                ..
            } => return Some(Changed::OneShotOfAllKeyboards),
            Decision::Unlatched {
                ended: Ended::PressedAgain,
                ..
            } => return Some(Changed::OneShotPressedAgain),
            Decision::NotLatched {
                why: Ordinary::Held { .. },
                ..
            } => return Some(Changed::OneShotHeld),
            Decision::Again { .. } => return Some(Changed::TapSentAgain),
            Decision::Outlasts { .. } => return Some(Changed::OneShotOutlasts),
            Decision::Resumes { .. } => self.waiting.clear(),
            _ => {}
        }
        None
    }
}
