//! One call into the engine, for one keyboard.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::device::{Device, Did, Down, KeyEvent, Latch};
use crate::keymap::{Action, Hold, Keymap};
use crate::{
    Decision, DeviceId, Emit, Ended, Engine, Key, LayerId, Micros, Observer, Ordinary, RuleId,
};

/// The state a call changes and where its results go.
pub struct Step<'e, O> {
    engine: &'e mut Engine,
    device: usize,
    /// When the call happens. A key that waited was pressed earlier.
    pub now: Micros,
    out: &'e mut Vec<Emit>,
    observer: &'e mut O,
    /// Something other than a modifier was typed by the current event.
    typed: bool,
}

impl<'e, O: Observer> Step<'e, O> {
    pub fn new(
        engine: &'e mut Engine,
        device: usize,
        now: Micros,
        out: &'e mut Vec<Emit>,
        observer: &'e mut O,
    ) -> Self {
        Self {
            engine,
            device,
            now,
            out,
            observer,
            typed: false,
        }
    }

    pub fn note(&mut self, decision: Decision) {
        if O::ON {
            self.observer.note(self.now, self.id(), decision);
        }
    }

    fn id(&self) -> DeviceId {
        DeviceId(u16::try_from(self.device).unwrap_or(u16::MAX))
    }

    pub fn dev(&mut self) -> &mut Device {
        // `device` is an index checked by `Engine::key` / `Engine::advance`.
        #[allow(clippy::indexing_slicing)]
        &mut self.engine.devices[self.device]
    }

    /// Runs one event through the rules now.
    pub fn run(&mut self, event: KeyEvent) {
        self.typed = false;
        let KeyEvent { key, press, .. } = event;
        if press && self.dev().down.iter().any(|d| d.key == key) {
            self.note(Decision::Repeat { key });
            return;
        }
        self.note(Decision::Input { key, press });
        if press {
            self.press(event);
        } else {
            self.release(event);
        }
        if self.typed {
            self.use_one_shots();
        }
    }

    fn press(&mut self, event: KeyEvent) {
        let key = event.key;
        let latched = self.take_latch(key);
        let keymap = Arc::clone(&self.engine.keymap);
        let found = self.find_rule(&keymap, key);
        let (rule, did) = match found {
            None => {
                self.note(Decision::PassedThrough { key });
                self.send(key, true);
                (None, Did::Keys(vec![key]))
            }
            Some((rule, action)) => {
                self.note(Decision::Matched { rule });
                (Some(rule), self.act(event, action, latched))
            }
        };
        self.dev().down.push(Down { key, rule, did });
    }

    fn find_rule<'k>(&mut self, keymap: &'k Keymap, key: Key) -> Option<(RuleId, &'k Action)> {
        let (now, id) = (self.now, self.id());
        let device = self.engine.devices.get(self.device)?;
        let block = keymap.blocks.get(device.block?)?;
        let (layers, ime) = (&self.engine.layers, &self.engine.ime);
        let observer = &mut *self.observer;
        device.rule_for(block, key, layers, ime, |rule, term| {
            if O::ON {
                let term = u16::try_from(term).unwrap_or(u16::MAX);
                observer.note(now, id, Decision::Skipped { rule, term });
            }
        })
    }

    /// Starts `action`; returns what the release has to undo.
    fn act(&mut self, event: KeyEvent, action: &Action, latched: Option<Key>) -> Did {
        match action {
            Action::Keys(keys) => {
                for &key in keys {
                    self.send(key, true);
                }
                Did::Keys(keys.clone())
            }
            Action::Type(keys) => {
                for &key in keys {
                    self.send(key, true);
                    self.send(key, false);
                }
                Did::Nothing
            }
            Action::Layer(layer) => {
                self.hold_layer(*layer);
                Did::Layer(*layer)
            }
            Action::Toggle(layer) => {
                let changed = self.engine.layers.toggle(*layer);
                self.note_layer(*layer, changed);
                Did::Nothing
            }
            Action::TapHold { limit, typing, .. } => Did::Undecided {
                since: event.at,
                limit: *limit,
                typing: *typing,
            },
            // A second tap takes the latch back.
            Action::Once { modifier, .. } if latched == Some(*modifier) => {
                self.note(Decision::TakenBack {
                    modifier: *modifier,
                });
                Did::Nothing
            }
            Action::Once { modifier, .. } => {
                self.send(*modifier, true);
                let dev = self.dev();
                dev.turn = dev.turn.wrapping_add(1);
                Did::Once {
                    modifier: *modifier,
                    used: None,
                    turn: dev.turn,
                }
            }
        }
    }

    fn release(&mut self, event: KeyEvent) {
        let key = event.key;
        let Some(at) = self.dev().down.iter().position(|d| d.key == key) else {
            // It was down before the engine started.
            self.note(Decision::PassedThrough { key });
            if self.engine.held.keys().any(|held| held == key) {
                self.note(Decision::Shared { key, press: false });
            } else {
                self.send(key, false);
            }
            return;
        };
        let down = self.dev().down.remove(at);
        if !matches!(down.did, Did::Undecided { .. }) {
            self.note(Decision::ReleasedAsPressed {
                key,
                rule: down.rule,
            });
        }
        match down.did {
            Did::Undecided { since, .. } => self.released_undecided(event, down.rule, since),
            Did::Once {
                modifier,
                used: None,
                turn,
            } => self.latch(event, down.rule, modifier, turn),
            Did::Once {
                modifier,
                used: Some(why),
                ..
            } => {
                self.note(Decision::NotLatched { modifier, why });
                self.send(modifier, false);
            }
            did => self.undo(did),
        }
    }

    /// Ends what a held key was doing.
    pub fn undo(&mut self, did: Did) {
        match did {
            Did::Keys(keys) => {
                for &key in keys.iter().rev() {
                    self.send(key, false);
                }
            }
            Did::Layer(layer) => {
                let changed = self.engine.layers.let_go(layer);
                self.note_layer(layer, changed);
            }
            Did::Once { modifier, .. } => self.send(modifier, false),
            Did::Nothing | Did::Undecided { .. } => {}
        }
    }

    /// Starts the hold side of a tap-hold key. A hold can type, too.
    pub fn start_hold(&mut self, hold: Hold) -> Did {
        self.typed = false;
        let did = self.begin_hold(hold);
        if self.typed {
            self.use_one_shots();
        }
        did
    }

    fn begin_hold(&mut self, hold: Hold) -> Did {
        match hold {
            Hold::Layer(layer) => {
                self.hold_layer(layer);
                Did::Layer(layer)
            }
            Hold::Key(key) => {
                self.send(key, true);
                Did::Keys(vec![key])
            }
        }
    }

    pub fn send(&mut self, key: Key, press: bool) {
        self.typed |= press && !key.is_modifier();
        let changes = if press {
            self.engine.held.press(key)
        } else {
            self.engine.held.release(key)
        };
        if changes {
            self.out.push(Emit { key, press });
            self.note(Decision::Sent { key, press });
        } else {
            self.note(Decision::Shared { key, press });
        }
    }

    fn hold_layer(&mut self, layer: LayerId) {
        let changed = self.engine.layers.hold(layer);
        self.note_layer(layer, changed);
    }

    fn note_layer(&mut self, layer: LayerId, changed: bool) {
        let on = self.engine.layers.is_on(layer);
        self.note(if changed {
            Decision::Layer { layer, on }
        } else {
            Decision::LayerShared { layer }
        });
    }

    /// Ends everything this keyboard holds, the latest first.
    pub fn let_go_of_all(&mut self) {
        self.dev().waiting.clear();
        for down in core::mem::take(&mut self.dev().down).into_iter().rev() {
            let Down { key, rule, did } = down;
            self.note(Decision::Input { key, press: false });
            self.note(Decision::ReleasedAsPressed { key, rule });
            self.undo(did);
        }
        for latch in core::mem::take(&mut self.dev().latches) {
            self.unlatch(latch, Ended::Cancelled);
        }
    }

    fn latch(&mut self, event: KeyEvent, rule: Option<RuleId>, modifier: Key, turn: u32) {
        let timeout = match self.action_of(rule) {
            Some(Action::Once { timeout, .. }) => timeout,
            _ => 0,
        };
        let latches = &mut self.dev().latches;
        let at = latches.partition_point(|l| l.turn < turn);
        latches.insert(
            at,
            Latch {
                key: event.key,
                modifier,
                since: event.at,
                timeout,
                turn,
                outlasts: false,
            },
        );
        self.note(Decision::Latched { modifier });
    }

    /// Cancels the latch `key` made, if any, and returns its modifier.
    fn take_latch(&mut self, key: Key) -> Option<Key> {
        let at = self.dev().latches.iter().position(|l| l.key == key)?;
        let latch = self.dev().latches.remove(at);
        self.unlatch(latch, Ended::Cancelled);
        Some(latch.modifier)
    }

    pub fn unlatch(&mut self, latch: Latch, ended: Ended) {
        self.note(Decision::Unlatched {
            modifier: latch.modifier,
            ended,
        });
        self.send(latch.modifier, false);
    }

    /// Something was typed: latched modifiers have done their job, held ones
    /// are ordinary modifiers from now on. Modifiers are held for the computer,
    /// so this is true for those of every keyboard.
    fn use_one_shots(&mut self) {
        let typing = self.device;
        for device in 0..self.engine.devices.len() {
            self.device = device;
            for down in &mut self.dev().down {
                if let Did::Once { used, .. } = &mut down.did {
                    if device == typing {
                        *used = Some(Ordinary::Used);
                    } else {
                        used.get_or_insert(Ordinary::UsedElsewhere);
                    }
                }
            }
            for latch in core::mem::take(&mut self.dev().latches) {
                self.unlatch(latch, Ended::Used);
            }
        }
        self.device = typing;
    }

    pub fn action_of(&self, rule: Option<RuleId>) -> Option<Action> {
        let device = self.engine.devices.get(self.device)?;
        let block = self.engine.keymap.blocks.get(device.block?)?;
        Some(block.rule(rule?)?.action.clone())
    }
}
