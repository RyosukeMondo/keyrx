//! Old configuration types to a [`Keymap`].

use keyrx_core::config::{
    BaseKeyMapping as Old, Condition, ConditionItem, ConfigRoot, DeviceConfig, KeyCode, KeyMapping,
};
use keyrx_core::runtime::KeyLookup;
use keyrx_engine::{
    matches_pattern, Action, Block, Hold, Key, Keymap, LayerId, Rule, Term, Typing, USUAL_LIMIT,
};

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
            ConditionItem::InputLanguage(tag) => Term::Language(tag.to_lowercase(), is),
        }
    }

    /// What `condition` asks for, without repetitions; `None` if it never
    /// holds. No system reports a language like `ja_jp`: asking for it is never
    /// true, asking for another one always.
    fn terms(&mut self, condition: &Condition) -> Option<Vec<Term>> {
        let mut terms: Vec<Term> = Vec::new();
        for term in self.all_terms(condition) {
            match &term {
                Term::Language(tag, is) if !keyrx_config::is_language(tag) => {
                    if *is {
                        return None;
                    }
                }
                _ if terms.contains(&term) => {}
                _ => terms.push(term),
            }
        }
        Some(terms)
    }

    fn all_terms(&mut self, condition: &Condition) -> Vec<Term> {
        match condition {
            Condition::ModifierActive(id) => vec![Term::Layer(self.modifier(*id), true)],
            Condition::LockActive(id) => vec![Term::Layer(self.lock(*id), true)],
            Condition::AllActive(all) => all.iter().map(|i| self.term(i, true)).collect(),
            Condition::NotActive(none) => none.iter().map(|i| self.term(i, false)).collect(),
            Condition::DeviceMatches(pattern) => vec![Term::Device(pattern.clone())],
            Condition::ImeActive => vec![Term::Ime(true)],
            Condition::InputLanguage(tag) => vec![Term::Language(tag.to_lowercase(), true)],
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
                tap: vec![key(*tap)],
                hold: Hold::Layer(self.modifier(*hold_modifier)),
                limit: micros(*threshold_ms),
                typing: Typing::Decides,
                pause: 0,
            },
            Old::HoldOnly {
                hold_modifier,
                threshold_ms,
                ..
            } => Action::TapHold {
                tap: Vec::new(),
                hold: Hold::Layer(self.modifier(*hold_modifier)),
                limit: micros(*threshold_ms),
                typing: Typing::Decides,
                pause: 0,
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
                tap: tap.map(key).into_iter().collect(),
                hold: Hold::Key(key(*hold)),
                limit: micros(*threshold_ms),
                typing: if matches!(old, Old::TapHoldKey { .. }) {
                    Typing::Decides
                } else {
                    Typing::Ignored
                },
                pause: 0,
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
                let mut keys: Vec<Key> = Vec::new();
                for k in wanted.map(|(_, k)| k).chain([*to]).map(key) {
                    if !keys.contains(&k) {
                        keys.push(k);
                    }
                }
                Action::Keys(keys)
            }
            Old::Sequence { keys, .. } => Action::Type(keys.iter().copied().map(key).collect()),
            Old::OneShot {
                modifier,
                timeout_ms,
                ..
            } => Action::Once {
                modifier: key(*modifier),
                timeout: micros(*timeout_ms),
                limit: USUAL_LIMIT,
            },
        }
    }
}

/// Translates a configuration. Everything the old format can say has a
/// counterpart, or never did anything.
#[must_use]
pub fn convert(old: &ConfigRoot) -> Converted {
    let mut layers = Layers::default();
    let mut dead = Vec::new();
    let mut devices: Vec<(String, Vec<Rule>)> = Vec::new();
    for device in &old.devices {
        let pattern = &device.identifier.pattern;
        let (rules, never) = rules(device, &mut layers);
        dead.extend(never);
        if pattern.is_empty() || devices.iter().any(|(p, _)| matches_pattern(pattern, p)) {
            // No keyboard is left for it.
            dead.extend(rules);
            continue;
        }
        devices.push((device.identifier.pattern.clone(), rules));
    }
    if devices.is_empty() {
        devices.push(("*".into(), Vec::new()));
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

/// The rules for one kind of keyboard, and those that never did anything.
fn rules(device: &DeviceConfig, layers: &mut Layers) -> (Vec<Rule>, Vec<Rule>) {
    let (mut found, mut never): (Vec<Rule>, Vec<Rule>) = Default::default();
    // The old engine tries rules with a condition first.
    let (base, conditional): (Vec<_>, Vec<_>) = device
        .mappings
        .iter()
        .partition(|m| matches!(m, KeyMapping::Base(_)));
    for mapping in conditional.into_iter().chain(base) {
        let (when, mappings) = match mapping {
            KeyMapping::Base(base) => (Some(Vec::new()), std::slice::from_ref(base)),
            KeyMapping::Conditional {
                condition,
                mappings,
            } => (layers.terms(condition), mappings.as_slice()),
        };
        for old in mappings {
            let rule = Rule {
                key: key(old.source_key()),
                with: Vec::new(),
                when: when.clone().unwrap_or_default(),
                action: layers.action(old),
                line: 0,
            };
            if when.is_some() {
                found.push(rule);
            } else {
                never.push(rule);
            }
        }
    }
    let mut reached = reached(device, layers);
    let (rules, hidden) = found.into_iter().partition(|rule| {
        let at = reached
            .iter()
            .position(|(key, when)| (*key, when) == (rule.key, &rule.when));
        at.map(|at| reached.swap_remove(at)).is_some()
    });
    never.extend::<Vec<Rule>>(hidden);
    (rules, never)
}

/// Key and conditions of every rule the old engine could get to. It tries a
/// rule for "neither A nor B" after an earlier one for "not A", which then
/// always wins; the new engine would try the narrower one first.
fn reached(device: &DeviceConfig, layers: &mut Layers) -> Vec<(Key, Vec<Term>)> {
    let mut reached: Vec<(Key, Vec<Term>)> = Vec::new();
    for (code, conditions) in KeyLookup::from_device_config(device).conditions_in_lookup_order() {
        let mut earlier: Vec<Vec<Term>> = Vec::new();
        for condition in conditions {
            let Some(when) = condition.map_or_else(|| Some(Vec::new()), |c| layers.terms(c)) else {
                continue;
            };
            let hidden = |e: &Vec<Term>| e.iter().all(|t| when.iter().any(|u| t.same_as(u)));
            if !earlier.iter().any(hidden) {
                earlier.push(when);
            }
        }
        reached.extend(earlier.into_iter().map(|when| (key(code), when)));
    }
    reached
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
