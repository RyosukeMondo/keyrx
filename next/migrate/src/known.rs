//! Defects of the old engine that the new one does not repeat.
//!
//! Each was found by [`crate::check`] and is shown on the old engine alone in
//! `tests/known_defects.rs`. When one happens, the old engine's later output
//! is wrong, so [`crate::check`] types something else instead; if it cannot,
//! the comparison of that stream ends there and is counted.

use keyrx_core::config::KeyCode;
use keyrx_engine::{
    same_language, Action, Block, Decision, Ended, Hold, Key, Keymap, LayerId, Outcome, RuleId,
    Term, Why,
};

/// A known defect of the old engine.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Known {
    /// A key with different tap-hold settings on two layers keeps the ones it
    /// used first.
    FirstTapHoldSticks,
    /// A layer, toggle or sequence key released on another layer is released
    /// as what it means there; its own layer stays on.
    ReleasedAsSomethingElse,
    /// A latched one-shot key pressed on a layer where it means something else
    /// leaves the modifier down.
    LatchForgotten,
    /// When two keyboards are due at the same moment, a hash map decides which
    /// goes first, and with shared layers that changes what is typed.
    KeyboardsInHashOrder,
    /// Two keys hold one layer: the first to let go switches it off for both.
    LayerOfTwoKeys,
    /// A tap-hold or one-shot key that waited for another decision is judged
    /// by when the wait ended, not by when it was typed.
    WaitedKeyForgetsTime,
    /// A hold that types a key does not use up a one-shot modifier, so that
    /// applies to two keys.
    HoldKeepsOneShot,
    /// A key that is another one-shot modifier on this layer only ends the
    /// first one.
    SecondOneShotIgnored,
}

/// Follows one keyboard's decisions and spots [`Known`] defects.
#[derive(Clone, Debug)]
pub struct Watch {
    names: Vec<String>,
    block: Option<usize>,
    /// The tap-hold action each key used first.
    first: Vec<(Key, Action)>,
    /// The modifier of the key being pressed, once its latch was cancelled.
    unlatched: Option<Key>,
    /// One-shot keys that are down, and modifiers that are latched.
    once_down: Vec<Key>,
    latches: Vec<Key>,
    pressing: Option<Key>,
    /// Keys that stopped waiting in this call, and whether a latch began.
    resumed: Vec<Key>,
    latched: bool,
}

/// What conditions depend on, besides the keyboard.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub layers: Vec<bool>,
    pub ime: bool,
    pub language: String,
}

impl World {
    pub fn layer(&mut self, layer: LayerId, on: bool) {
        if let Some(state) = self.layers.get_mut(usize::from(layer.0)) {
            *state = on;
        }
    }
}

impl Watch {
    #[must_use]
    pub fn new(names: Vec<String>, block: Option<usize>) -> Self {
        Self {
            names,
            block,
            first: Vec::new(),
            unlatched: None,
            once_down: Vec::new(),
            latches: Vec::new(),
            pressing: None,
            resumed: Vec::new(),
            latched: false,
        }
    }

    /// The engine is about to be called again.
    pub fn next_call(&mut self) {
        self.resumed.clear();
        self.latched = false;
    }

    /// Whether the old engine goes wrong at this decision.
    pub fn see(&mut self, keymap: &Keymap, world: &World, decision: Decision) -> Option<Known> {
        let block = keymap.blocks.get(self.block?)?;
        self.follow_one_shots(block, decision);
        match decision {
            Decision::Input { key, press, .. } => {
                self.pressing = press.then_some(key);
                self.unlatched = None;
                None
            }
            Decision::Unlatched {
                ended: Ended::TimeUp,
                ..
            } => (self.latched && !self.resumed.is_empty()).then_some(Known::WaitedKeyForgetsTime),
            Decision::Unlatched { modifier, .. } => {
                self.unlatched = self.pressing.and(Some(modifier));
                None
            }
            Decision::Latched { .. } => {
                self.latched = true;
                None
            }
            Decision::Resumes { key, .. } => {
                self.resumed.push(key);
                None
            }
            Decision::Decided {
                rule,
                outcome: Outcome::Hold,
                ..
            } if self.hold_types(block, rule) => Some(Known::HoldKeepsOneShot),
            Decision::Decided {
                key,
                why: Why::TimeUp,
                ..
            } => self
                .resumed
                .contains(&key)
                .then_some(Known::WaitedKeyForgetsTime),
            Decision::LayerShared { .. } => Some(Known::LayerOfTwoKeys),
            Decision::PassedThrough { .. } => self.unlatched.map(|_| Known::LatchForgotten),
            Decision::Matched { rule } => self.matched(block, rule),
            Decision::ReleasedAsPressed { key, rule } => {
                let action = &block.rule(rule?)?.action;
                let untracked = match action {
                    Action::Layer(_) | Action::Toggle(_) | Action::Type(_) => true,
                    Action::Keys(keys) => keys.is_empty(),
                    _ => false,
                };
                let now = self.rule_now(block, world, key);
                (untracked && now != rule).then_some(Known::ReleasedAsSomethingElse)
            }
            _ => None,
        }
    }

    fn follow_one_shots(&mut self, block: &Block, decision: Decision) {
        match decision {
            Decision::Matched { rule } => {
                let rule = block.rule(rule);
                let once = rule.filter(|r| matches!(r.action, Action::Once { .. }));
                self.once_down.extend(once.map(|r| r.key));
            }
            Decision::ReleasedAsPressed { key, .. } => self.once_down.retain(|k| *k != key),
            Decision::Latched { modifier } => self.latches.push(modifier),
            Decision::Unlatched { modifier, .. } => {
                let at = self.latches.iter().position(|m| *m == modifier);
                at.map(|at| self.latches.remove(at));
            }
            _ => {}
        }
    }

    /// The hold side of `rule` types a key while a one-shot modifier is on.
    fn hold_types(&self, block: &Block, rule: RuleId) -> bool {
        let hold = match block.rule(rule).map(|r| &r.action) {
            Some(Action::TapHold { hold, .. }) => *hold,
            _ => return false,
        };
        let types = matches!(hold, Hold::Key(key) if !key.is_modifier());
        types && !(self.once_down.is_empty() && self.latches.is_empty())
    }

    fn matched(&mut self, block: &Block, rule: RuleId) -> Option<Known> {
        let rule = block.rule(rule)?;
        if let Some(before) = self.unlatched {
            match rule.action {
                Action::Once { modifier, .. } if modifier == before => {}
                Action::Once { .. } => return Some(Known::SecondOneShotIgnored),
                _ => return Some(Known::LatchForgotten),
            }
        }
        if !matches!(rule.action, Action::TapHold { .. }) {
            return None;
        }
        match self.first.iter().find(|(key, _)| *key == rule.key) {
            Some((_, first)) => (*first != rule.action).then_some(Known::FirstTapHoldSticks),
            None => {
                self.first.push((rule.key, rule.action.clone()));
                None
            }
        }
    }

    /// The rule the old engine would look up for `key` now.
    fn rule_now(&self, block: &Block, world: &World, key: Key) -> Option<RuleId> {
        let holds = |term: &Term| match term {
            Term::Layer(id, on) => world.layers.get(usize::from(id.0)) == Some(on),
            Term::Ime(on) => world.ime == *on,
            Term::Language(tag, is) => same_language(&world.language, tag) == *is,
            Term::Device(pattern) => {
                let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
                keyrx_core::runtime::device_pattern::matches_any(&names, pattern)
            }
            // The old configuration cannot ask for an application or a held
            // modifier, and nobody tells it here.
            Term::App(..) | Term::Held(..) => false,
        };
        block
            .candidates(key)
            .find(|(_, rule)| rule.when.iter().all(holds))
            .map(|(id, _)| id)
    }
}

/// The old name of a key.
#[must_use]
pub fn old_key(key: Key) -> Option<KeyCode> {
    let name = key.name()?;
    // The old type has no lookup by name, but its parser does. The parser
    // reads "Katakana" as another key, so the number is checked too.
    keyrx_core::parser::validators::parse_physical_key(name)
        .ok()
        .filter(|&code| crate::convert::key(code) == key)
}
