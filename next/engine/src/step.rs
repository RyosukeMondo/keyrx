//! One call into the engine, for one keyboard.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::keymap::{Action, Hold, Keymap};
use crate::keys::{Did, Down, KeyEvent, Keys, Latch, Switch};
use crate::{
    Decision, DeviceId, Emit, Ended, Engine, Hand, Key, LayerId, Micros, Observer, Ordinary,
    RuleId, Skipped, Why,
};

/// The state a call changes and where its results go.
pub struct Step<'e, O> {
    pub engine: &'e mut Engine,
    /// The keyboard whose key is handled.
    pub device: usize,
    /// When the call happens. A key that waited was pressed earlier.
    pub now: Micros,
    out: &'e mut Vec<Emit>,
    observer: &'e mut O,
    /// Something other than a modifier was typed by the current event.
    typed: bool,
    /// When the key that is handled was pressed.
    pub pressed: Micros,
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
            pressed: now,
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
        let KeyEvent {
            switch, press, at, ..
        } = event;
        self.pressed = at;
        let key = switch.key;
        self.device = switch.device;
        if press && self.keys().is_down(event) {
            self.note(Decision::Repeat { key });
            return;
        }
        self.note(Decision::Input {
            key,
            press,
            nth: event.order,
        });
        if press {
            self.press(event);
        } else {
            self.release(event);
        }
        self.after_typing();
    }

    /// Follows up what was just sent, if that was something typed.
    fn after_typing(&mut self) {
        if self.typed {
            self.keys().typed_at = Some(self.pressed);
            self.use_one_shots();
        }
    }

    fn press(&mut self, event: KeyEvent) {
        if !self.begins_chord(event) {
            self.press_by_rule(event);
        }
    }

    /// A key that waited for a chord in vain is an ordinary one.
    pub fn press_alone(&mut self, event: KeyEvent) {
        self.typed = false;
        self.press_by_rule(event);
        self.after_typing();
    }

    fn press_by_rule(&mut self, event: KeyEvent) {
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
                (Some(rule), self.act(event, rule, action, again))
            }
        };
        self.keys().down.push(Down {
            switch,
            order: event.order,
            rule,
            did,
        });
    }

    fn find_rule<'k>(&mut self, keymap: &'k Keymap, key: Key) -> Option<(RuleId, &'k Action)> {
        let (now, id) = (self.now, self.id());
        let device = self.engine.devices.get(self.device)?;
        let block = keymap.blocks.get(device.block?)?;
        let (layers, computer) = (&self.engine.layers, &self.engine.computer);
        let observer = &mut *self.observer;
        device.rule_for(block, key, layers, computer, |rule, term| {
            if O::ON {
                let when = block.rule(rule).and_then(|r| r.when.get(term));
                let skipped = Skipped {
                    rule,
                    term: u16::try_from(term).unwrap_or(u16::MAX),
                    unknown: when.is_some_and(|term| !computer.knows(term)),
                };
                observer.note(now, id, Decision::Skipped(skipped));
            }
        })
    }

    /// Starts `action`; returns what the release has to undo.
    pub fn act(&mut self, event: KeyEvent, rule: RuleId, action: &Action, again: bool) -> Did {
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
            Action::TapHold {
                limit,
                typing,
                pause,
                ..
            } => {
                if let Some(ago) = self.typed_within(event.at, *pause) {
                    let why = Why::JustTyped { ago, pause: *pause };
                    return self.tap_at_once(event.switch.key, rule, why, 0);
                }
                Did::Undecided {
                    since: event.at,
                    limit: *limit,
                    typing: *typing,
                }
            }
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

    /// How long before `at` the last key was typed, if that is less than
    /// `pause`.
    fn typed_within(&mut self, at: Micros, pause: Micros) -> Option<Micros> {
        let ago = at.saturating_sub(self.keys().typed_at?);
        (ago < pause).then_some(ago)
    }

    fn release(&mut self, event: KeyEvent) {
        let key = event.switch.key;
        let Some(at) = self.keys().place(event) else {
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
            did => {
                let did = self.keys().end_chord(event.switch, did);
                self.undo(did);
            }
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
            Did::Nothing | Did::Undecided { .. } | Did::Gathering { .. } | Did::Member { .. } => {}
        }
    }

    /// Does something that can type outside of [`Step::run`].
    pub fn typing_by_itself(&mut self, start: impl FnOnce(&mut Self) -> Did) -> Did {
        self.typed = false;
        let did = start(self);
        self.after_typing();
        did
    }

    /// Starts the hold side of a tap-hold key.
    pub fn start_hold(&mut self, hold: Hold) -> Did {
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

    /// Types `key` and holds it. A modifier is only tapped: a tap must not
    /// change the keys that follow.
    pub fn hold_tap(&mut self, key: Key) -> Did {
        if key.is_modifier() {
            self.type_key(key);
            return Did::Nothing;
        }
        self.press_anew(key);
        Did::Keys(vec![key])
    }

    /// Down and up again.
    pub fn type_key(&mut self, key: Key) {
        self.press_anew(key);
        self.send(key, false);
    }

    /// Down. A key that something else holds goes up first, or nothing would be
    /// typed. A modifier that is held does what it is for already.
    fn press_anew(&mut self, key: Key) {
        if key.is_modifier() || !self.engine.held.keys().any(|held| held == key) {
            return self.send(key, true);
        }
        self.typed = true;
        self.engine.held.press(key);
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
        for down in go.into_iter().rev() {
            let (key, rule, did) = (down.switch.key, down.rule, down.did);
            // As if released right after its press.
            let (press, nth) = (false, down.order + 1);
            self.note(Decision::Input { key, press, nth });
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

    /// Whether `switch` would only type something if it were pressed now.
    pub fn only_types(&self, switch: Switch) -> bool {
        let Switch { device, key } = switch;
        let rule = self.engine.rule_for(device_id(device), key);
        let block = self.engine.block(device);
        let rule = rule.and_then(|id| block?.rule(id));
        rule.map_or(!key.is_modifier(), |rule| rule.action.only_types())
    }

    /// Whether both keys belong to the same hand, each by its own keyboard.
    pub fn same_hand(&self, a: Switch, b: Switch) -> bool {
        let hand = |s: Switch| {
            let block = self.engine.block(s.device);
            block.map_or_else(|| Hand::usual(s.key), |b| b.hand(s.key))
        };
        hand(a).same(hand(b))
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
