//! From what a script said to a keymap.
//!
//! The order of the rules and the numbers of the layers are those the old
//! compiler and `keyrx-migrate` give, so profiles can be compared as they are.

use std::collections::BTreeMap;

use keyrx_config::is_language;
use keyrx_engine::{matches_pattern, Action, Block, Hold, Key, Keymap, LayerId, Rule, Term};

use crate::names::{layer_in_script, layer_name};
use crate::place::{At, Places};
use crate::state::{sorted, Conditional, Device, Entry, Item, Settings, State};

/// Layers in the order they are met.
#[derive(Default)]
struct Layers(Vec<LayerId>);

impl Layers {
    /// The final number of the layer that was called `raw` so far.
    fn number(&mut self, raw: LayerId) -> LayerId {
        let known = self.0.iter().position(|l| *l == raw);
        let at = known.unwrap_or_else(|| {
            self.0.push(raw);
            self.0.len() - 1
        });
        LayerId(u16::try_from(at).unwrap_or(u16::MAX))
    }

    fn term(&mut self, term: &Term) -> Term {
        match term {
            Term::Layer(raw, is) => Term::Layer(self.number(*raw), *is),
            other => other.clone(),
        }
    }

    fn action(&mut self, mut action: Action) -> Action {
        if let Action::Layer(raw)
        | Action::Toggle(raw)
        | Action::TapHold {
            hold: Hold::Layer(raw),
            ..
        } = &mut action
        {
            *raw = self.number(*raw);
        }
        action
    }
}

/// A rule on its way into the keymap.
struct Found {
    rule: Rule,
    at: At,
    /// Its conditions as written, which decide the order; `None`: no `when`.
    asked: Option<Vec<Term>>,
}

/// A block for some keyboards on its way into the keymap.
#[derive(Default)]
struct Kept {
    pattern: String,
    at: At,
    settings: Settings,
    rules: Vec<Found>,
}

/// Turns the closed blocks of `state` into a keymap; rules that can never
/// apply are left out and noted.
pub fn finish(state: &mut State) -> (Keymap, Places) {
    let mut layers = Layers::default();
    let mut kept: Vec<Kept> = Vec::new();
    for mut device in std::mem::take(&mut state.devices) {
        let (pattern, at) = (device.pattern.clone(), device.at);
        let settings = std::mem::take(&mut device.settings);
        let rules = rules(state, device, &mut layers);
        let takes = |k: &&Kept| matches_pattern(&pattern, &k.pattern);
        if pattern.is_empty() {
            let text = "no keyboard has an empty name, so this block is never used";
            state.note(at, text.into());
        } else if let Some(first) = kept.iter().find(takes) {
            let text = format!(
                "this block is never used: the one in {} takes the same keyboards; put the \
                 narrower name first",
                state.seen_from(first.at, at)
            );
            state.note(at, text);
        } else {
            kept.push(Kept {
                pattern,
                at,
                settings,
                rules,
            });
        }
    }
    drop_unreachable(state, &layers, &mut kept);
    if kept.is_empty() {
        kept.push(Kept {
            pattern: "*".into(),
            ..Kept::default()
        });
    }
    let mut places = Vec::new();
    let mut blocks = Vec::new();
    for kept in kept {
        let found = kept.rules;
        places.push(found.iter().map(|f| (f.at.file, f.at.line)).collect());
        let rules = found.into_iter().map(|f| f.rule).collect();
        let Settings {
            hands,
            chord_time,
            exact,
        } = kept.settings;
        let hands = hands.into_iter().map(|(key, hand, _)| (key, hand));
        let block = Block::new(kept.pattern, rules).with_hands(hands.collect());
        let block = block.with_exact_modifiers(exact.is_some());
        blocks.push(match chord_time {
            Some((time, _)) => block.with_chord_time(time),
            None => block,
        });
    }
    let layers = layers.0.into_iter().map(layer_name).collect();
    let places = Places::new(state.files.clone(), places);
    (Keymap { blocks, layers }, places)
}

/// The rules for one kind of keyboard: those with a condition first, because
/// they are tried first.
fn rules(state: &mut State, device: Device, layers: &mut Layers) -> Vec<Found> {
    let mut found = Vec::new();
    let mut always = Vec::new();
    for item in device.items {
        match item {
            Item::Always(entry) => always.push(entry),
            Item::When(block) => conditional(state, block, layers, &mut found),
        }
    }
    let base = always
        .into_iter()
        .map(|e| rule(e, None, Vec::new(), layers));
    found.extend(base);
    drop_hidden(state, found)
}

fn rule(entry: Entry, asked: Option<Vec<Term>>, when: Vec<Term>, layers: &mut Layers) -> Found {
    let action = layers.action(entry.action);
    Found {
        rule: Rule {
            key: entry.key,
            with: entry.with,
            when,
            action,
            line: entry.at.line,
        },
        at: entry.at,
        asked,
    }
}

fn conditional(state: &mut State, block: Conditional, layers: &mut Layers, found: &mut Vec<Found>) {
    let asked: Vec<Term> = block.when.iter().map(|t| layers.term(t)).collect();
    let mut when: Vec<Term> = Vec::new();
    let mut never = None;
    for term in &asked {
        match term {
            // No system reports a language like `ja_jp`: it is never on.
            Term::Language(tag, is) if !is_language(tag) => {
                never = never.or(is.then_some(tag));
            }
            _ => when.push(term.clone()),
        }
    }
    if let Some(tag) = never {
        let text = format!(
            "no computer reports a language \"{tag}\", so this block never applies; write it \
             like LANG_ja or LANG_en-US"
        );
        state.note(block.at, text);
    }
    for entry in block.entries {
        let rule = rule(entry, Some(asked.clone()), when.clone(), layers);
        if never.is_none() {
            found.push(rule);
        }
    }
}

/// `general` holds whenever `specific` does, and not the other way round.
fn more_general(general: &[Term], specific: &[Term]) -> bool {
    let within = |a: &[Term], b: &[Term]| a.iter().all(|t| b.contains(t));
    within(general, specific) && !within(specific, general)
}

/// Leaves out rules that the old engine never got to, because an earlier one
/// for the same key always wins. The new engine would try the narrower one
/// first, so keeping them would change what a profile does.
fn drop_hidden(state: &mut State, found: Vec<Found>) -> Vec<Found> {
    let mut by_key: BTreeMap<Vec<Key>, Vec<usize>> = BTreeMap::new();
    for (at, new) in found.iter().enumerate() {
        let order = by_key.entry(sorted(new.rule.keys())).or_default();
        let general = |other: &usize| {
            let other = found.get(*other).and_then(|o| o.asked.as_ref());
            let asked = new.asked.as_ref();
            other.zip(asked).is_some_and(|(o, a)| more_general(o, a))
        };
        let place = order.iter().position(general).unwrap_or(order.len());
        order.insert(place, at);
    }
    // For every rule that is hidden, the one that hides it.
    let mut hidden: BTreeMap<usize, usize> = BTreeMap::new();
    for order in by_key.values() {
        let mut earlier: Vec<usize> = Vec::new();
        for &at in order {
            let when = |at: usize| found.get(at).map_or(&[][..], |f| f.rule.when.as_slice());
            let hides = |e: &&usize| {
                when(**e)
                    .iter()
                    .all(|t| when(at).iter().any(|u| t.same_as(u)))
            };
            match earlier.iter().find(hides) {
                // Of two with the very same conditions the first written stays.
                Some(&by) if by > at && when(by) == when(at) => {
                    earlier
                        .iter_mut()
                        .filter(|e| **e == by)
                        .for_each(|e| *e = at);
                    hidden.insert(by, at);
                }
                Some(&by) => {
                    hidden.insert(at, by);
                }
                None => earlier.push(at),
            }
        }
    }
    let places: Vec<At> = found.iter().map(|f| f.at).collect();
    let mut kept = Vec::new();
    for (at, rule) in found.into_iter().enumerate() {
        let Some(by) = hidden.get(&at) else {
            kept.push(rule);
            continue;
        };
        let by = places.get(*by).copied().unwrap_or_default();
        let text = format!(
            "this rule never applies, because the one in {} always comes first",
            state.seen_from(by, rule.at)
        );
        state.note(rule.at, text);
    }
    kept
}

/// Leaves out rules for a layer that no key switches on.
fn drop_unreachable(state: &mut State, layers: &Layers, kept: &mut [Kept]) {
    let mut noted: Vec<LayerId> = Vec::new();
    loop {
        let switched: Vec<LayerId> = kept
            .iter()
            .flat_map(|k| &k.rules)
            .filter_map(|f| match f.rule.action {
                Action::Layer(id)
                | Action::Toggle(id)
                | Action::TapHold {
                    hold: Hold::Layer(id),
                    ..
                } => Some(id),
                _ => None,
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let off = |rule: &Rule| {
            rule.when.iter().find_map(|t| match t {
                Term::Layer(id, true) if switched.binary_search(id).is_err() => Some(*id),
                _ => None,
            })
        };
        let mut dropped = false;
        for kept in kept.iter_mut() {
            kept.rules.retain(|f| {
                let Some(id) = off(&f.rule) else {
                    return true;
                };
                dropped = true;
                if !noted.contains(&id) {
                    noted.push(id);
                    let raw = layers.0.get(usize::from(id.0)).copied().unwrap_or(id);
                    let text = format!(
                        "no key switches on {}, so the rules for it never apply",
                        layer_in_script(raw)
                    );
                    state.note(f.at, text);
                }
                false
            });
        }
        if !dropped {
            return;
        }
    }
}
