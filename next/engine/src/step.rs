//! One call into the engine, for one keyboard.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::keymap::{Action, Hold, Keymap};
use crate::keys::{Did, Down, KeyEvent, Keys, Latch, Switch};
use crate::{
    Decision, DeviceId, Emit, Ended, Engine, Key, LayerId, Micros, Observer, Ordinary, RuleId,
};

/// The state a call changes and where its results go.
pub struct Step<'e, O> {
    engine: &'e mut Engine,
    /// The keyboard whose key is handled.
    pub device: usize,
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
        device_id(self.device)
    }

    pub fn keys(&mut self) -> &mut Keys {
        &mut self.engine.keys
    }

    /// Runs one event through the rules now.
    pub fn run(&mut self, event: KeyEvent) {
        self.typed = false;
        let KeyEvent { switch, press, .. } = event;
        let key = switch.key;
        self.device = switch.device;
        if press && self.keys().place(switch).is_some() {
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
        let switch = event.switch;
        let key = switch.key;
        let latch = self.take_latch(switch);
        let keymap = Arc::clone(&self.engine.keymap);
        let found = self.find_rule(&keymap, key);
        let again = latch.is_some_and(|latch| self.goes_on(latch, found.map(|(_, a)| a)));
        let (rule, did) = match found {
            None => {
                self.note(Decision::PassedThrough { key });
                self.send(key, true);
                (None, Did::Keys(vec![key]))
            }
            Some((rule, action)) => {
                self.note(Decision::Matched { rule });
                (Some(rule), self.act(event, action, again))
            }
        };
        self.keys().down.push(Down { switch, rule, did });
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
    fn act(&mut self, event: KeyEvent, action: &Action, again: bool) -> Did {
        match action {
            Action::Keys(keys) => {
                for &key in keys {
                    self.send(key, true);
                }
                Did::Keys(keys.clone())
            }
            Action::Type(keys) => {
                for &key in keys {
                    self.type_key(key);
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
            Action::Once { modifier, .. } => {
                if !again {
                    self.send(*modifier, true);
                }
                let keys = self.keys();
                keys.turn = keys.turn.wrapping_add(1);
                Did::Once {
                    modifier: *modifier,
                    since: event.at,
                    used: again.then_some(Ordinary::PressedAgain),
                    turn: keys.turn,
                }
            }
        }
    }

    fn release(&mut self, event: KeyEvent) {
        let key = event.switch.key;
        let Some(at) = self.keys().place(event.switch) else {
            // It was down before the engine started.
            self.note(Decision::PassedThrough { key });
            if self.engine.held.keys().any(|held| held == key) {
                self.note(Decision::Shared { key, press: false });
            } else {
                self.send(key, false);
            }
            return;
        };
        let down = self.keys().down.remove(at);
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
                since,
                used,
                turn,
            } => {
                let after = event.at.saturating_sub(since);
                let (timeout, limit) = self.once_times(down.rule);
                let held = (after >= limit).then_some(Ordinary::Held { after, limit });
                match used.or(held) {
                    None => self.latch(event, timeout, modifier, turn),
                    Some(why) => {
                        self.note(Decision::NotLatched { modifier, why });
                        self.send(modifier, false);
                    }
                }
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

    /// Down and up again. A key that something else holds goes up first, or
    /// nothing would be typed; it stays down for the other one. A modifier that
    /// is held does what it is for already.
    pub fn type_key(&mut self, key: Key) {
        if key.is_modifier() || !self.engine.held.keys().any(|held| held == key) {
            self.send(key, true);
            self.send(key, false);
            return;
        }
        self.typed = true;
        self.note(Decision::Again { key });
        for press in [false, true] {
            self.out.push(Emit { key, press });
            self.note(Decision::Sent { key, press });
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

    /// Ends everything this keyboard holds, the latest first, and forgets what
    /// it typed that still waits.
    pub fn unplug(&mut self) {
        let device = self.device;
        let was = self.keys().undecided().map(|d| d.switch.device);
        self.keys().waiting.retain(|w| w.switch.device != device);
        let others = |d: &Down| d.switch.device != device;
        let down = core::mem::take(&mut self.keys().down);
        let (stay, go): (Vec<_>, Vec<_>) = down.into_iter().partition(others);
        self.keys().down = stay;
        for Down { switch, rule, did } in go.into_iter().rev() {
            let key = switch.key;
            self.note(Decision::Input { key, press: false });
            self.note(Decision::ReleasedAsPressed { key, rule });
            self.undo(did);
        }
        let latches = core::mem::take(&mut self.keys().latches);
        let others = |l: &Latch| l.switch.device != device;
        let (stay, go): (Vec<_>, Vec<_>) = latches.into_iter().partition(others);
        self.keys().latches = stay;
        for latch in go {
            self.unlatch(latch, Ended::Cancelled);
        }
        if was == Some(device) {
            self.nothing_to_wait_for();
        }
    }

    /// `timeout` and `limit` of a one-shot rule.
    fn once_times(&self, rule: Option<RuleId>) -> (Micros, Micros) {
        match self.action_of(rule) {
            Some(Action::Once { timeout, limit, .. }) => (timeout, limit),
            _ => (0, Micros::MAX),
        }
    }

    fn latch(&mut self, event: KeyEvent, timeout: Micros, modifier: Key, turn: u32) {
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
    fn take_latch(&mut self, switch: Switch) -> Option<Latch> {
        let latches = &mut self.keys().latches;
        let at = latches.iter().position(|l| l.switch == switch)?;
        Some(latches.remove(at))
    }

    /// The key that made `latch` is pressed again and does `action`. If that
    /// is the same modifier, the key takes it over: `true`.
    fn goes_on(&mut self, latch: Latch, action: Option<&Action>) -> bool {
        let modifier = latch.modifier;
        let same = matches!(action, Some(Action::Once { modifier: m, .. }) if *m == modifier);
        if same {
            let ended = Ended::PressedAgain;
            self.note(Decision::Unlatched { modifier, ended });
        } else {
            self.unlatch(latch, Ended::Cancelled);
        }
        same
    }

    /// Ends `latch`; told for the keyboard that made it.
    pub fn unlatch(&mut self, latch: Latch, ended: Ended) {
        let device = core::mem::replace(&mut self.device, latch.switch.device);
        self.note(Decision::Unlatched {
            modifier: latch.modifier,
            ended,
        });
        self.send(latch.modifier, false);
        self.device = device;
    }

    /// Something was typed: latched modifiers have done their job, held ones
    /// are ordinary modifiers from now on. Modifiers are held for the computer,
    /// so this is true for those of every keyboard.
    fn use_one_shots(&mut self) {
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

    pub fn action_of(&self, rule: Option<RuleId>) -> Option<Action> {
        let device = self.engine.devices.get(self.device)?;
        let block = self.engine.keymap.blocks.get(device.block?)?;
        Some(block.rule(rule?)?.action.clone())
    }
}

pub fn device_id(index: usize) -> DeviceId {
    DeviceId(u16::try_from(index).unwrap_or(u16::MAX))
}
