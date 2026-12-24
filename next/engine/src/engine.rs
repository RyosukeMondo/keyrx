//! The engine: the only place that changes keyboard state.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::device::{Device, Did, Down, Ime, KeyEvent, Latch};
use crate::keymap::{Action, Hold, Keymap};
use crate::output::Held;
use crate::{Decision, Key, LayerId, Micros, Observer, RuleId};

/// A keyboard given to [`Engine::attach`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct DeviceId(pub u16);

/// A key event to send to the computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Emit {
    pub key: Key,
    pub press: bool,
}

/// All keyboards, the layers they share, and the output they share.
#[derive(Clone, Debug)]
pub struct Engine {
    keymap: Arc<Keymap>,
    devices: Vec<Device>,
    layers: Vec<bool>,
    ime: Ime,
    held: Held,
    clock: Micros,
}

/// One call into the engine: the state it changes and where results go.
pub(crate) struct Step<'e, O> {
    pub engine: &'e mut Engine,
    pub device: usize,
    pub now: Micros,
    pub out: &'e mut Vec<Emit>,
    pub observer: &'e mut O,
    /// Something other than a modifier was typed by the current event.
    typed: bool,
}

impl Engine {
    #[must_use]
    pub fn new(keymap: Arc<Keymap>) -> Self {
        Self {
            layers: vec![false; keymap.layers.len()],
            keymap,
            devices: Vec::new(),
            ime: Ime::default(),
            held: Held::default(),
            clock: 0,
        }
    }

    /// Adds a keyboard known by `names`. The first block that matches one of
    /// them applies; without one its keys pass through unchanged.
    pub fn attach(&mut self, names: Vec<String>) -> DeviceId {
        self.devices.push(Device::new(&self.keymap, names));
        DeviceId(u16::try_from(self.devices.len() - 1).unwrap_or(u16::MAX))
    }

    /// Tells the engine about the input method, for rules that ask.
    pub fn set_ime(&mut self, on: bool, language: &str) {
        self.ime.on = on;
        self.ime.language.clear();
        self.ime.language.push_str(language);
    }

    /// Handles one key event. Everything due before `at` happens first, so a
    /// host whose timer is late gets the same result as one that is not.
    pub fn key<O: Observer>(
        &mut self,
        at: Micros,
        device: DeviceId,
        key: Key,
        press: bool,
        out: &mut Vec<Emit>,
        observer: &mut O,
    ) {
        self.advance(at, out, observer);
        let at = self.clock.max(at);
        self.clock = at;
        let device = usize::from(device.0);
        if device < self.devices.len() {
            Step {
                engine: self,
                device,
                now: at,
                out,
                observer,
                typed: false,
            }
            .input(KeyEvent { at, key, press });
        }
    }

    /// Lets time pass: decides every tap-hold key and one-shot modifier whose
    /// time ran out by `now`, each at the moment it ran out.
    pub fn advance<O: Observer>(&mut self, now: Micros, out: &mut Vec<Emit>, observer: &mut O) {
        while let Some(due) = self.next_deadline().filter(|&due| due <= now) {
            let due = due.max(self.clock);
            self.clock = due;
            for device in 0..self.devices.len() {
                Step {
                    engine: self,
                    device,
                    now: due,
                    out,
                    observer,
                    typed: false,
                }
                .time_is_up();
            }
        }
    }

    /// When [`Engine::advance`] has something to do next. The host sleeps
    /// until then; there is no need to poll.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Micros> {
        self.devices.iter().filter_map(Device::next_deadline).min()
    }

    /// [`Engine::next_deadline`] of one keyboard.
    #[must_use]
    pub fn next_deadline_of(&self, device: DeviceId) -> Option<Micros> {
        self.devices.get(usize::from(device.0))?.next_deadline()
    }

    /// Output keys that are down now. A host that stops releases these.
    pub fn held(&self) -> impl Iterator<Item = Key> + '_ {
        self.held.keys()
    }

    /// The layers that are on.
    pub fn layers_on(&self) -> impl Iterator<Item = LayerId> + '_ {
        (0..)
            .zip(&self.layers)
            .filter_map(|(id, &on)| on.then_some(LayerId(id)))
    }

    #[must_use]
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// The block of the keymap that applies to `device`.
    #[must_use]
    pub fn block_of(&self, device: DeviceId) -> Option<usize> {
        self.devices.get(usize::from(device.0))?.block
    }

    /// The rule `key` would use if it were pressed now.
    #[must_use]
    pub fn rule_for(&self, device: DeviceId, key: Key) -> Option<RuleId> {
        let device = self.devices.get(usize::from(device.0))?;
        let block = self.keymap.blocks.get(device.block?)?;
        device
            .rule_for(block, key, &self.layers, &self.ime, |_, _| {})
            .map(|(id, _)| id)
    }
}

impl<O: Observer> Step<'_, O> {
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
        if self.dev().down.iter().any(|d| d.key == key) {
            self.note(Decision::Repeat { key });
            return;
        }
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
    fn act(&mut self, event: KeyEvent, action: &Action, latched: bool) -> Did {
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
                self.switch(*layer, true);
                Did::Layer(*layer)
            }
            Action::Toggle(layer) => {
                let on = self.engine.layers.get(usize::from(layer.0)) == Some(&true);
                self.switch(*layer, !on);
                Did::Nothing
            }
            Action::TapHold { limit, typing, .. } => Did::Undecided {
                since: event.at,
                limit: *limit,
                typing: *typing,
            },
            // A second tap takes the latch back.
            Action::Once { .. } if latched => Did::Nothing,
            Action::Once { modifier, .. } => {
                self.send(*modifier, true);
                let dev = self.dev();
                dev.turn = dev.turn.wrapping_add(1);
                Did::Once {
                    modifier: *modifier,
                    used: false,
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
            self.send(key, false);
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
                used: false,
                turn,
            } => self.latch(event, down.rule, modifier, turn),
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
            Did::Layer(layer) => self.switch(layer, false),
            Did::Once { modifier, .. } => self.send(modifier, false),
            Did::Nothing | Did::Undecided { .. } => {}
        }
    }

    /// Starts the hold side of a tap-hold key.
    pub fn start_hold(&mut self, hold: Hold) -> Did {
        match hold {
            Hold::Layer(layer) => {
                self.switch(layer, true);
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

    fn switch(&mut self, layer: LayerId, on: bool) {
        if let Some(state) = self.engine.layers.get_mut(usize::from(layer.0)) {
            if *state != on {
                *state = on;
                self.note(Decision::Layer { layer, on });
            }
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
            },
        );
        self.note(Decision::Latched { modifier });
    }

    /// Cancels the latch `key` made, if any.
    fn take_latch(&mut self, key: Key) -> bool {
        let Some(at) = self.dev().latches.iter().position(|l| l.key == key) else {
            return false;
        };
        let latch = self.dev().latches.remove(at);
        self.unlatch(latch);
        true
    }

    pub fn unlatch(&mut self, latch: Latch) {
        self.note(Decision::Unlatched {
            modifier: latch.modifier,
        });
        self.send(latch.modifier, false);
    }

    /// Something was typed: latched modifiers have done their job, held ones
    /// are ordinary modifiers from now on.
    fn use_one_shots(&mut self) {
        for down in &mut self.dev().down {
            if let Did::Once { used, .. } = &mut down.did {
                *used = true;
            }
        }
        for latch in core::mem::take(&mut self.dev().latches) {
            self.unlatch(latch);
        }
    }

    pub fn action_of(&self, rule: Option<RuleId>) -> Option<Action> {
        let device = self.engine.devices.get(self.device)?;
        let block = self.engine.keymap.blocks.get(device.block?)?;
        Some(block.rule(rule?)?.action.clone())
    }
}
