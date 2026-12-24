//! Defects of the old engine that the new one does not repeat.
//!
//! Each was found by [`crate::check`] and is shown on the old engine alone in
//! `tests/known_defects.rs`. When one happens, the old engine's later output
//! is wrong, so the comparison of that stream ends there and is counted.

use keyrx_core::config::KeyCode;
use keyrx_engine::{Action, Block, Decision, Key, Keymap, LayerId, RuleId, Term};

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
}

/// Follows one keyboard's decisions and spots [`Known`] defects.
#[derive(Clone, Debug)]
pub struct Watch {
    names: Vec<String>,
    block: Option<usize>,
    /// The tap-hold action each key used first.
    first: Vec<(Key, Action)>,
    /// The key being pressed, once its latch was cancelled.
    unlatched: Option<Key>,
    pressing: Option<Key>,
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
            pressing: None,
        }
    }

    /// Whether the old engine goes wrong at this decision.
    pub fn see(&mut self, keymap: &Keymap, world: &World, decision: Decision) -> Option<Known> {
        let block = keymap.blocks.get(self.block?)?;
        match decision {
            Decision::Input { key, press } => {
                self.pressing = press.then_some(key);
                self.unlatched = None;
                None
            }
            Decision::Unlatched { .. } => {
                self.unlatched = self.pressing;
                None
            }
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

    fn matched(&mut self, block: &Block, rule: RuleId) -> Option<Known> {
        let rule = block.rule(rule)?;
        let once = matches!(rule.action, Action::Once { .. });
        if self.unlatched.is_some() && !once {
            return Some(Known::LatchForgotten);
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
            Term::Language(tag, is) => (world.language == *tag) == *is,
            Term::Device(pattern) => {
                let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
                keyrx_core::runtime::device_pattern::matches_any(&names, pattern)
            }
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
