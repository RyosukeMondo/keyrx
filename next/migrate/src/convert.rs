//! Old configuration types to a [`Keymap`].

use keyrx_core::config::{
    BaseKeyMapping as Old, Condition, ConditionItem, ConfigRoot, KeyCode, KeyMapping,
};
use keyrx_engine::{Action, Block, Hold, Key, Keymap, LayerId, Rule, Term, Typing};

/// A translated configuration.
#[derive(Clone, Debug)]
pub struct Converted {
    pub keymap: Keymap,
    /// Rules left out because they never did anything: an earlier one for the
    /// same key and condition always won, or no key switches on their layer.
    pub dead: Vec<Rule>,
}

pub(crate) fn key(code: KeyCode) -> Key {
    Key(code as u16)
}

#[derive(Default)]
struct Layers(Vec<String>);

impl Layers {
    fn id(&mut self, name: String) -> LayerId {
        let at = self.0.iter().position(|l| *l == name).unwrap_or_else(|| {
            self.0.push(name);
            self.0.len() - 1
        });
        LayerId(u16::try_from(at).unwrap_or(u16::MAX))
    }

    /// Old custom modifier `MD_XX`: a layer that is on while a key is down.
    fn modifier(&mut self, id: u8) -> LayerId {
        self.id(format!("md_{id:02x}"))
    }

    /// Old custom lock `LK_XX`: a layer that a key switches on and off.
    fn lock(&mut self, id: u8) -> LayerId {
        self.id(format!("lk_{id:02x}"))
    }

    fn term(&mut self, item: &ConditionItem, is: bool) -> Term {
        match item {
            ConditionItem::ModifierActive(id) => Term::Layer(self.modifier(*id), is),
            ConditionItem::LockActive(id) => Term::Layer(self.lock(*id), is),
            ConditionItem::ImeActive => Term::Ime(is),
            ConditionItem::InputLanguage(tag) => Term::Language(tag.clone(), is),
        }
    }

    fn terms(&mut self, condition: &Condition) -> Vec<Term> {
        match condition {
            Condition::ModifierActive(id) => vec![Term::Layer(self.modifier(*id), true)],
            Condition::LockActive(id) => vec![Term::Layer(self.lock(*id), true)],
            Condition::AllActive(all) => all.iter().map(|i| self.term(i, true)).collect(),
            Condition::NotActive(none) => none.iter().map(|i| self.term(i, false)).collect(),
            Condition::DeviceMatches(pattern) => vec![Term::Device(pattern.clone())],
            Condition::ImeActive => vec![Term::Ime(true)],
            Condition::InputLanguage(tag) => vec![Term::Language(tag.clone(), true)],
        }
    }

    fn action(&mut self, old: &Old) -> Action {
        let micros = |ms: u16| u64::from(ms) * 1000;
        match old {
            Old::Simple { to, .. } => Action::Keys(vec![key(*to)]),
            Old::Modifier { modifier_id, .. } => Action::Layer(self.modifier(*modifier_id)),
            Old::Lock { lock_id, .. } => Action::Toggle(self.lock(*lock_id)),
            Old::TapHold {
                tap,
                hold_modifier,
                threshold_ms,
                ..
            } => Action::TapHold {
                tap: Some(key(*tap)),
                hold: Hold::Layer(self.modifier(*hold_modifier)),
                limit: micros(*threshold_ms),
                typing: Typing::Decides,
            },
            Old::HoldOnly {
                hold_modifier,
                threshold_ms,
                ..
            } => Action::TapHold {
                tap: None,
                hold: Hold::Layer(self.modifier(*hold_modifier)),
                limit: micros(*threshold_ms),
                typing: Typing::Decides,
            },
            Old::TapHoldKey {
                tap,
                hold,
                threshold_ms,
                ..
            }
            | Old::TapHoldKeyTimeoutOnly {
                tap,
                hold,
                threshold_ms,
                ..
            } => Action::TapHold {
                tap: tap.map(key),
                hold: Hold::Key(key(*hold)),
                limit: micros(*threshold_ms),
                typing: if matches!(old, Old::TapHoldKey { .. }) {
                    Typing::Decides
                } else {
                    Typing::Ignored
                },
            },
            Old::ModifiedOutput {
                to,
                shift,
                ctrl,
                alt,
                win,
                ..
            } => {
                let modifiers = [
                    (*shift, KeyCode::LShift),
                    (*ctrl, KeyCode::LCtrl),
                    (*alt, KeyCode::LAlt),
                    (*win, KeyCode::LMeta),
                ];
                let wanted = modifiers.into_iter().filter(|(on, _)| *on);
                let keys = wanted.map(|(_, k)| k).chain([*to]).map(key);
                Action::Keys(keys.collect())
            }
            Old::Sequence { keys, .. } => Action::Type(keys.iter().copied().map(key).collect()),
            Old::OneShot {
                modifier,
                timeout_ms,
                ..
            } => Action::Once {
                modifier: key(*modifier),
                timeout: micros(*timeout_ms),
            },
        }
    }
}

/// Translates a configuration. Everything the old format can say has a
/// counterpart, so this cannot fail.
#[must_use]
pub fn convert(old: &ConfigRoot) -> Converted {
    let mut layers = Layers::default();
    let mut dead = Vec::new();
    let mut devices = Vec::new();
    for device in &old.devices {
        let mut rules: Vec<Rule> = Vec::new();
        let mut add = |when: &[Term], old: &Old, layers: &mut Layers| {
            let rule = Rule {
                key: key(old.source_key()),
                when: when.to_vec(),
                action: layers.action(old),
                line: 0,
            };
            let same = |r: &Rule| r.key == rule.key && r.when == rule.when;
            if rules.iter().any(same) {
                dead.push(rule);
            } else {
                rules.push(rule);
            }
        };
        for mapping in &device.mappings {
            match mapping {
                KeyMapping::Base(base) => add(&[], base, &mut layers),
                KeyMapping::Conditional {
                    condition,
                    mappings,
                } => {
                    let mut when: Vec<Term> = Vec::new();
                    for term in layers.terms(condition) {
                        if !when.contains(&term) {
                            when.push(term);
                        }
                    }
                    for base in mappings {
                        add(&when, base, &mut layers);
                    }
                }
            }
        }
        devices.push((device.identifier.pattern.clone(), rules));
    }
    while let Some(rule) = take_unreachable(&mut devices) {
        dead.push(rule);
    }
    let blocks = devices.into_iter();
    let blocks = blocks
        .map(|(pattern, rules)| Block::new(pattern, rules))
        .collect();
    Converted {
        keymap: Keymap {
            blocks,
            layers: layers.0,
        },
        dead,
    }
}

/// Removes one rule that needs a layer no other rule switches on.
fn take_unreachable(devices: &mut [(String, Vec<Rule>)]) -> Option<Rule> {
    let switched: Vec<LayerId> = devices
        .iter()
        .flat_map(|(_, rules)| rules)
        .filter_map(|rule| match rule.action {
            Action::Layer(id) | Action::Toggle(id) => Some(id),
            Action::TapHold {
                hold: Hold::Layer(id),
                ..
            } => Some(id),
            _ => None,
        })
        .collect();
    let unreachable = |term: &Term| matches!(term, Term::Layer(id, true) if !switched.contains(id));
    devices.iter_mut().find_map(|(_, rules)| {
        let at = rules.iter().position(|r| r.when.iter().any(unreachable))?;
        Some(rules.remove(at))
    })
}
