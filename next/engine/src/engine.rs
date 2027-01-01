//! The engine: the only place that changes keyboard state.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::device::{Computer, Device, Now};
use crate::keymap::{Block, Keymap, Term};
use crate::keys::{Keys, Switch};
use crate::layers::Layers;
use crate::output::Held;
use crate::sending::Borrowed;
use crate::step::Step;
use crate::{Key, LayerId, Micros, Observer, RuleId};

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
    pub(crate) keymap: Arc<Keymap>,
    pub(crate) devices: Vec<Device>,
    pub(crate) keys: Keys,
    pub(crate) layers: Layers,
    pub(crate) computer: Computer,
    pub(crate) held: Held,
    pub(crate) borrowed: Borrowed,
    clock: Micros,
    /// The longest pause a rule of the keymap asks for.
    pause: Micros,
}

impl Engine {
    #[must_use]
    pub fn new(keymap: Arc<Keymap>) -> Self {
        Self {
            layers: Layers::new(keymap.layers.len()),
            pause: keymap.longest_pause(),
            keymap,
            devices: Vec::new(),
            keys: Keys::default(),
            computer: Computer::default(),
            held: Held::default(),
            borrowed: Borrowed::default(),
            clock: 0,
        }
    }

    /// Adds a keyboard known by `names`. The first block that matches one of
    /// them applies; without one its keys pass through unchanged.
    pub fn attach(&mut self, names: Vec<String>) -> DeviceId {
        self.add_device(Device::new(&self.keymap, names))
    }

    /// For a preview, choose the block independently of the names used by
    /// conditions. With no block, keys pass through unchanged.
    pub fn attach_to_block(&mut self, names: Vec<String>, block: Option<usize>) -> DeviceId {
        let block = block.filter(|&i| i < self.keymap.blocks.len());
        self.add_device(Device { names, block })
    }

    fn add_device(&mut self, device: Device) -> DeviceId {
        self.devices.push(device);
        DeviceId(u16::try_from(self.devices.len() - 1).unwrap_or(u16::MAX))
    }

    /// The names of every keyboard, in the order of their ids.
    pub fn keyboards(&self) -> impl Iterator<Item = &[String]> {
        self.devices.iter().map(|d| d.names.as_slice())
    }

    /// The input method changed at `at`, for rules that ask. Everything due
    /// before that happens first.
    pub fn set_ime<O: Observer>(
        &mut self,
        at: Micros,
        on: bool,
        language: &str,
        out: &mut Vec<Emit>,
        observer: &mut O,
    ) {
        self.advance(at, out, observer);
        let ime = &mut self.computer.ime;
        ime.on = on;
        ime.language.clear();
        ime.language.push_str(language);
    }

    /// What [`Engine::set_ime`] said last.
    #[must_use]
    pub fn ime(&self) -> (bool, &str) {
        (self.computer.ime.on, &self.computer.ime.language)
    }

    /// Another application is in front since `at`, known by `names` (the name
    /// of its program, say, and the title of its window), by no name if there
    /// is none. `None`: the host cannot tell, as before the first call; then no
    /// rule that asks for an application applies, not even one for all but
    /// some. Everything due before that happens first. A key that is
    /// down keeps doing what it does; one that still waits gets the rules of
    /// the application its output will arrive in.
    pub fn set_app<O: Observer>(
        &mut self,
        at: Micros,
        names: Option<&[String]>,
        out: &mut Vec<Emit>,
        observer: &mut O,
    ) {
        self.advance(at, out, observer);
        self.computer.app = names.map(<[String]>::to_vec);
    }

    /// What [`Engine::set_app`] said last.
    #[must_use]
    pub fn app(&self) -> Option<&[String]> {
        self.computer.app.as_deref()
    }

    /// Switches a layer on as if a toggle key had been pressed before: where a
    /// recording begins.
    pub fn begin_with(&mut self, layer: LayerId) {
        if !self.layers.is_on(layer) {
            self.layers.toggle(layer);
        }
    }

    fn step<'e, O: Observer>(
        &'e mut self,
        device: usize,
        out: &'e mut Vec<Emit>,
        observer: &'e mut O,
    ) -> Step<'e, O> {
        let now = self.clock;
        Step::new(self, device, now, out, observer)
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
        let at = self.clock;
        let device = usize::from(device.0);
        if device < self.devices.len() {
            let switch = Switch { device, key };
            let event = self.keys.event(at, switch, press);
            self.step(device, out, observer).input(event);
        }
    }

    /// Lets time pass: decides every tap-hold key and one-shot modifier whose
    /// time ran out by `now`, each at the moment it ran out. A `now` before
    /// the last call counts as that call's time.
    pub fn advance<O: Observer>(&mut self, now: Micros, out: &mut Vec<Emit>, observer: &mut O) {
        while let Some(due) = self.next_deadline().filter(|&due| due <= now) {
            self.clock = self.clock.max(due);
            self.step(0, out, observer).time_passed();
        }
        self.clock = self.clock.max(now);
    }

    /// The keyboard was unplugged: lets go of everything it held. If other
    /// keyboards waited for a key of it, they go on. Its id is not used again.
    pub fn detach<O: Observer>(
        &mut self,
        at: Micros,
        device: DeviceId,
        out: &mut Vec<Emit>,
        observer: &mut O,
    ) {
        self.advance(at, out, observer);
        let device = usize::from(device.0);
        if device < self.devices.len() {
            self.step(device, out, observer).unplug();
        }
    }

    /// The latest time it was told.
    #[must_use]
    pub fn now(&self) -> Micros {
        self.clock
    }

    /// No key is down, nothing is waiting, and the last key was typed long
    /// enough ago: only toggled layers, the input method and the
    /// application in front influence what comes next.
    #[must_use]
    pub fn at_rest(&self) -> bool {
        let over = |at: Micros| self.clock.saturating_sub(at) >= self.pause;
        self.keys.at_rest() && self.keys.typed_at.is_none_or(over)
    }

    /// When [`Engine::advance`] has something to do next. The host sleeps
    /// until then; there is no need to poll.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Micros> {
        self.keys.deadlines().map(|(at, _)| at).min()
    }

    /// [`Engine::next_deadline`] of one keyboard.
    #[must_use]
    pub fn next_deadline_of(&self, device: DeviceId) -> Option<Micros> {
        let of = |&(_, of): &(Micros, usize)| of == usize::from(device.0);
        self.keys.deadlines().filter(of).map(|(at, _)| at).min()
    }

    /// Output keys that are down now. A host that stops releases these.
    pub fn held(&self) -> impl Iterator<Item = Key> + '_ {
        let lifted = &self.borrowed.lifted;
        self.held.keys().filter(|key| !lifted.contains(key))
    }

    /// The layers that are on.
    pub fn layers_on(&self) -> impl Iterator<Item = LayerId> + '_ {
        self.layers.on()
    }

    /// The layers that a key switched on for good, not those a key holds.
    pub fn layers_toggled(&self) -> impl Iterator<Item = LayerId> + '_ {
        self.layers.toggled()
    }

    #[must_use]
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    pub(crate) fn state(&self) -> Now<'_> {
        Now {
            layers: &self.layers,
            computer: &self.computer,
            keys: &self.keys,
        }
    }

    pub(crate) fn block(&self, device: usize) -> Option<&Block> {
        self.keymap.blocks.get(self.devices.get(device)?.block?)
    }

    /// Whether all of `when` holds for this keyboard now.
    pub(crate) fn holds(&self, device: usize, when: &[Term]) -> bool {
        let device = self.devices.get(device);
        device.is_some_and(|d| d.failing_term(when, self.state()).is_none())
    }

    /// The block of the keymap that applies to `device`.
    #[must_use]
    pub fn block_of(&self, device: DeviceId) -> Option<usize> {
        self.devices.get(usize::from(device.0))?.block
    }

    /// Single-key rules in lookup order, including those after the first
    /// match. Each comes with the index of its first unmet condition, if any.
    pub fn candidates(
        &self,
        device: DeviceId,
        key: Key,
    ) -> impl Iterator<Item = (RuleId, Option<usize>)> + '_ {
        let index = usize::from(device.0);
        let pair = self.devices.get(index).zip(self.block(index));
        let now = self.state();
        pair.into_iter().flat_map(move |(device, block)| {
            block
                .candidates(key)
                .map(move |(id, rule)| (id, device.failing_term(&rule.when, now)))
        })
    }

    /// Chord rules whose conditions hold now, in lookup order. The caller
    /// still needs to distinguish chords by their complete set of keys.
    pub fn active_chords(&self, device: DeviceId) -> impl Iterator<Item = RuleId> + '_ {
        let index = usize::from(device.0);
        self.block(index)
            .into_iter()
            .flat_map(Block::chords)
            .filter(move |(_, rule)| self.holds(index, &rule.when))
            .map(|(id, _)| id)
    }

    /// The rule `key` would use if it were pressed now, by itself.
    #[must_use]
    pub fn rule_for(&self, device: DeviceId, key: Key) -> Option<RuleId> {
        let device = self.devices.get(usize::from(device.0))?;
        let block = self.keymap.blocks.get(device.block?)?;
        device
            .rule_for(block, key, self.state(), |_, _| {})
            .map(|(id, _)| id)
    }
}
