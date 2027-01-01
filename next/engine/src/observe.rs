//! Why the engine did what it did.

use crate::{DeviceId, Engine, Key, LayerId, Micros, RuleId};

/// How a tap-hold key was decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Tap,
    Hold,
    /// Tapped, but it has no tap key.
    Nothing,
}

/// What decided a tap-hold key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// It was released before the limit.
    ReleasedEarly,
    /// The limit passed.
    TimeUp,
    /// This key was pressed and released while it was down.
    OtherKeyTyped(Key),
    /// This key was pressed while it was down.
    OtherKeyPressed(Key),
    /// This key, pressed before it, was released first: see [`Decision::Rolled`].
    OtherKeyRolled(Key),
    /// This key of the same hand was typed next.
    SameHand(Key),
    /// Something was typed so shortly before it, less than `pause`.
    JustTyped { ago: Micros, pause: Micros },
    /// Too many keys were waiting for the decision.
    TooManyWaiting,
}

/// How a latched modifier ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ended {
    /// The next key was typed with it.
    Used,
    /// The keyboard was unplugged or the key means something else now.
    Cancelled,
    /// Its key was pressed again and holds the modifier from now on.
    PressedAgain,
    /// Its time ran out.
    TimeUp,
}

/// Why a one-shot key was an ordinary modifier, so that nothing waits for the
/// next key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ordinary {
    /// Another key was typed while it was down.
    Used,
    /// The same, but only on another keyboard.
    UsedElsewhere,
    /// It was down for so long, which is not a tap.
    Held { after: Micros, limit: Micros },
    /// Its first tap was still waiting for a key, and this one ended that.
    PressedAgain,
}

/// Why the first key of a possible chord is a key of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoChord {
    /// The other keys did not follow in time.
    TimeUp { within: Micros },
    /// This key was released before the chord was complete.
    Released(Key),
    /// This key of keyboard `on` was pressed, and no chord has it together with
    /// the keys that wait.
    OtherKey { key: Key, on: DeviceId },
    /// Too many keys were waiting for the decision.
    TooManyWaiting,
}

/// A rule that is for the key but does not apply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Skipped {
    pub rule: RuleId,
    /// The number of its term that does not hold.
    pub term: u16,
    /// Nobody knows whether that term holds.
    pub unknown: bool,
}

/// One step of reasoning, in the order it happened.
///
/// `nth` is the number of the key event it is about, counted from the first
/// event the engine was told: the same key can wait more than once, and be
/// released without having been pressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    /// A key event starts being handled.
    Input { key: Key, press: bool, nth: u64 },
    /// The key is already down (auto-repeat); nothing to decide.
    Repeat { key: Key },
    /// It waits until `behind` is known to be a tap or a hold.
    Waits {
        key: Key,
        press: bool,
        behind: Key,
        /// The keyboard of `behind`.
        on: DeviceId,
        /// When it happened: it can have to wait again later.
        since: Micros,
        nth: u64,
    },
    /// It waited and is handled now.
    Resumes { key: Key, press: bool, nth: u64 },
    /// This rule is for the key but does not apply.
    Skipped(Skipped),
    /// This rule applies.
    Matched { rule: RuleId },
    /// No rule applies: the key is sent as it is.
    PassedThrough { key: Key },
    /// Released the way it was pressed, whatever the layers are now.
    ReleasedAsPressed { key: Key, rule: Option<RuleId> },
    /// This key can begin a chord: it waits so long for the others.
    Gathers { key: Key, within: Micros },
    /// The key that waits for a chord could still have begun this one. Told
    /// just before [`Decision::Alone`], for the first few chords.
    CouldBegin { key: Key, rule: RuleId },
    /// It did not become a chord and is handled as a key of its own.
    Alone { key: Key, why: NoChord },
    /// This key completes the chord `rule` that `first` began.
    Joins {
        key: Key,
        rule: RuleId,
        first: Key,
        nth: u64,
    },
    /// This key was pressed `after` that time since `first`, which is still
    /// down: too late for the chord `rule` of both, which allows `within`.
    TooLate {
        key: Key,
        first: Key,
        rule: RuleId,
        after: Micros,
        within: Micros,
    },
    /// The chord that `key` began is complete. What follows is what it does.
    Chord { key: Key },
    /// A tap-hold key was decided.
    Decided {
        key: Key,
        rule: RuleId,
        outcome: Outcome,
        why: Why,
        after: Micros,
        limit: Micros,
    },
    /// `key` was held already, but is released before `over`, which was pressed
    /// after it and is not decided: `key` is tapped after all, and `over` held.
    /// `on` is the keyboard of `over`, `nth` the number of the release.
    Rolled {
        key: Key,
        over: Key,
        on: DeviceId,
        nth: u64,
    },
    /// A layer was switched.
    Layer { layer: LayerId, on: bool },
    /// A key took or let go of a layer that stays on because of another key.
    LayerShared { layer: LayerId },
    /// The modifier stays down for the next key.
    Latched { modifier: Key },
    /// A one-shot key was released and leaves nothing behind.
    NotLatched { modifier: Key, why: Ordinary },
    /// Its time ran out, but it stays until the key `behind`, pressed in time,
    /// is decided.
    Outlasts {
        /// The one-shot key.
        key: Key,
        modifier: Key,
        behind: Key,
        on: DeviceId,
    },
    /// The modifier that the one-shot key `key` left waiting ends.
    Unlatched {
        key: Key,
        modifier: Key,
        ended: Ended,
    },
    /// Sent to the computer.
    Sent { key: Key, press: bool },
    /// Something else holds this key, so it goes up and down again to be typed.
    Again { key: Key },
    /// Not sent: another key still holds (or already held) the same output.
    Shared { key: Key, press: bool },
}

/// Receives decisions.
pub trait Observer {
    /// `false` lets the engine skip work that only serves the observer.
    const ON: bool;
    fn note(&mut self, at: Micros, device: DeviceId, decision: Decision);

    /// Delivers the same decision with a read-only view of the engine.
    /// At a match the action has not started yet.
    fn note_with_state(&mut self, at: Micros, device: DeviceId, decision: Decision, _: &Engine) {
        self.note(at, device, decision);
    }
}

/// Observes nothing, at no cost.
#[derive(Clone, Copy, Debug, Default)]
pub struct Silent;

impl Observer for Silent {
    const ON: bool = false;
    fn note(&mut self, _: Micros, _: DeviceId, _: Decision) {}
}

impl<F: FnMut(Micros, DeviceId, Decision)> Observer for F {
    const ON: bool = true;
    fn note(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        self(at, device, decision);
    }
}
