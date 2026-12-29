//! A keymap in a form in which single rules are found and changed.

use std::collections::{BTreeMap, BTreeSet};

use keyrx_engine::{
    matches_pattern, more_general, Action, Block, Hand, Hold, Key, Keymap, LayerId, Micros,
    Modifier, Rule, Term, USUAL_CHORD_TIME,
};

use super::{Change, Changes, KeyboardIs, Place, RuleIs, There, Unfit};
use crate::layers::Layers;

/// Conditions in a form that is equal if they are written differently.
pub type When = BTreeSet<Asked>;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Asked {
    Layer(u16, bool),
    Ime(bool),
    Language(String, bool),
    Device(String),
    App(BTreeSet<String>, bool),
    Held(Modifier, bool),
}

pub fn when_of(terms: &[Term]) -> When {
    let asked = terms.iter().map(|term| match term {
        Term::Layer(id, is) => Asked::Layer(id.0, *is),
        Term::Ime(is) => Asked::Ime(*is),
        Term::Language(tag, is) => Asked::Language(tag.to_ascii_lowercase(), *is),
        Term::Device(pattern) => Asked::Device(pattern.to_ascii_lowercase()),
        Term::App(names, is) => {
            let names = names.iter().map(|n| n.to_ascii_lowercase());
            Asked::App(names.collect(), *is)
        }
        Term::Held(modifier, is) => Asked::Held(*modifier, *is),
    });
    asked.collect()
}

/// The keys of a rule, the same for J+K and K+J.
pub fn keys_of(keys: impl Iterator<Item = Key>) -> Vec<Key> {
    let mut keys: Vec<Key> = keys.collect();
    keys.sort_unstable();
    keys
}

/// The same with the layers of another table.
pub struct Renamed(Vec<LayerId>);

impl Renamed {
    pub fn new(from: &[String], to: &mut Layers) -> Self {
        Self(from.iter().map(|name| to.named(name).0).collect())
    }

    fn layer(&self, id: &mut LayerId) {
        if let Some(&to) = self.0.get(usize::from(id.0)) {
            *id = to;
        }
    }

    pub fn terms(&self, terms: &mut [Term]) {
        for term in terms {
            if let Term::Layer(id, _) = term {
                self.layer(id);
            }
        }
    }

    pub fn action(&self, action: &mut Action) {
        if let Action::Layer(id)
        | Action::Toggle(id)
        | Action::TapHold {
            hold: Hold::Layer(id),
            ..
        } = action
        {
            self.layer(id);
        }
    }

    pub fn change(&self, change: &mut Change) {
        let Change::Rule { at, was, now } = change else {
            return;
        };
        self.terms(&mut at.when);
        for is in [was, now].into_iter().flatten() {
            self.action(&mut is.action);
            if let Some(before) = &mut is.before {
                self.terms(before);
            }
        }
    }
}

/// A rule and its place among all of its keyboard.
#[derive(Clone, Debug)]
pub struct Numbered {
    nth: usize,
    pub when: When,
    pub rule: Rule,
}

#[derive(Clone, Debug)]
pub struct DraftBlock {
    pub pattern: String,
    pub chord_time: Micros,
    pub exact_modifiers: bool,
    pub hands: Vec<(Key, Hand)>,
    /// For the same keys, in the order they are tried.
    pub rules: BTreeMap<Vec<Key>, Vec<Numbered>>,
    /// The number for the next rule.
    next: usize,
}

#[derive(Default)]
pub struct Draft {
    pub layers: Layers,
    pub blocks: Vec<DraftBlock>,
}

/// Where a rule is put if nothing is said: before the first more general one.
pub fn usual_rule<'a>(tried: impl Iterator<Item = &'a [Term]>, when: &[Term]) -> usize {
    tried.take_while(|other| !more_general(other, when)).count()
}

fn terms(tried: &[Numbered]) -> impl Iterator<Item = &[Term]> {
    tried.iter().map(|r| r.rule.when.as_slice())
}

/// Where a keyboard is put if nothing is said: before one that would take its
/// keyboards.
pub fn usual_keyboard<'a>(
    mut patterns: impl ExactSizeIterator<Item = &'a str>,
    new: &str,
) -> usize {
    let count = patterns.len();
    let takes = |pattern: &str| matches_pattern(new, pattern);
    patterns.position(takes).unwrap_or(count)
}

impl DraftBlock {
    fn new(pattern: &str) -> Self {
        Self {
            pattern: pattern.to_owned(),
            chord_time: USUAL_CHORD_TIME,
            exact_modifiers: false,
            hands: Vec::new(),
            rules: BTreeMap::new(),
            next: 0,
        }
    }

    /// Puts `rule` where it is said, or in the usual place. A second one for the
    /// same case would never be used, so it is left out.
    fn put(&mut self, rule: Rule, before: Option<&[Term]>, nth: Option<usize>) {
        let nth = nth.unwrap_or(self.next);
        self.next = self.next.max(nth + 1);
        let when = when_of(&rule.when);
        let tried = self.rules.entry(keys_of(rule.keys())).or_default();
        if tried.iter().any(|r| r.when == when) {
            return;
        }
        let before = before.map(when_of);
        let said = before.and_then(|b| tried.iter().position(|r| r.when == b));
        let at = said.unwrap_or_else(|| usual_rule(terms(tried), &rule.when));
        tried.insert(at, Numbered { nth, when, rule });
    }

    fn take(&mut self, keys: &[Key], when: &When) -> Option<Numbered> {
        let tried = self.rules.get_mut(keys)?;
        let at = tried.iter().position(|r| r.when == *when)?;
        let taken = tried.remove(at);
        if tried.is_empty() {
            self.rules.remove(keys);
        }
        Some(taken)
    }

    pub fn find(&self, at: &Place) -> Option<&Rule> {
        let when = when_of(&at.when);
        let tried = self.rules.get(&keys_of(at.keys.iter().copied()))?;
        tried.iter().find(|r| r.when == when).map(|r| &r.rule)
    }

    pub fn count(&self) -> usize {
        self.rules.values().map(Vec::len).sum()
    }

    pub fn hand(&self, key: Key) -> Option<Hand> {
        let own = self.hands.iter().find(|(k, _)| *k == key);
        own.map(|&(_, hand)| hand)
    }

    /// The conditions as the rules of this keyboard already spell them.
    fn spelled(&self, when: &[Term]) -> Vec<Term> {
        let asked = when_of(when);
        let mut all = self.rules.values().flatten();
        let same = all.find(|r| r.when == asked);
        same.map_or_else(|| when.to_vec(), |r| r.rule.when.clone())
    }

    fn set(&mut self, at: &Place, was: Option<&RuleIs>, now: Option<&RuleIs>) {
        let (keys, when) = (keys_of(at.keys.iter().copied()), when_of(&at.when));
        if let (Some(was), Some(now)) = (was, now) {
            if was.before == now.before {
                let tried = self.rules.get_mut(&keys);
                let rule = tried.and_then(|t| t.iter_mut().find(|r| r.when == when));
                if let Some(rule) = rule {
                    rule.rule.action = now.action.clone();
                }
                return;
            }
        }
        let old = self.take(&keys, &when);
        let mut given = at.keys.iter().copied();
        let (Some(now), Some(key)) = (now, given.next()) else {
            return;
        };
        let rule = old.map_or_else(
            || Rule {
                key,
                with: given.collect(),
                when: self.spelled(&at.when),
                action: now.action.clone(),
                line: 0,
            },
            |old| Rule {
                action: now.action.clone(),
                ..old.rule
            },
        );
        self.put(rule, now.before.as_deref(), None);
    }

    fn keymap(self) -> Block {
        let mut all = Vec::new();
        for tried in self.rules.into_values() {
            // The places stay, and the rules take them in the order tried.
            let mut places: Vec<usize> = tried.iter().map(|r| r.nth).collect();
            places.sort_unstable();
            all.extend(places.into_iter().zip(tried.into_iter().map(|r| r.rule)));
        }
        all.sort_by_key(|(nth, _)| *nth);
        Block::new(self.pattern, all.into_iter().map(|(_, r)| r).collect())
            .with_chord_time(self.chord_time)
            .with_exact_modifiers(self.exact_modifiers)
            .with_hands(self.hands)
    }
}

impl Draft {
    /// `layers`: those that are known already.
    pub fn new(keymap: &Keymap, mut layers: Layers) -> Self {
        let renamed = Renamed::new(&keymap.layers, &mut layers);
        let mut blocks: Vec<DraftBlock> = Vec::new();
        for block in &keymap.blocks {
            if blocks.iter().any(|b| b.pattern == block.pattern) {
                continue; // It would never be used.
            }
            let mut draft = DraftBlock::new(&block.pattern);
            draft.chord_time = block.chord_time();
            draft.exact_modifiers = block.exact_modifiers();
            draft.hands = block.hands().to_vec();
            for (nth, rule) in block.rules().iter().enumerate() {
                let mut rule = rule.clone();
                renamed.terms(&mut rule.when);
                renamed.action(&mut rule.action);
                draft.put(rule, None, Some(nth));
            }
            blocks.push(draft);
        }
        Self { layers, blocks }
    }

    pub fn block(&self, pattern: &str) -> Option<&DraftBlock> {
        self.blocks.iter().find(|b| b.pattern == pattern)
    }

    /// What it says where `change` wants to change something, if that is not
    /// what the change expects.
    pub fn there(&self, change: &Change) -> Option<There> {
        let block = self.block(change.keyboard());
        let Some(block) = block else {
            let new = matches!(change, Change::Keyboard { was: None, .. });
            return (!new).then_some(There::Keyboard(false));
        };
        match change {
            Change::Rule { at, was, .. } => {
                let there = block.find(at).map(|r| &r.action);
                let same = there == was.as_ref().map(|w| &w.action);
                (!same).then(|| There::Rule(there.cloned()))
            }
            Change::ChordTime { was, .. } => {
                let there = block.chord_time;
                (there != *was).then_some(There::ChordTime(there))
            }
            Change::ExactModifiers { was, .. } => {
                let there = block.exact_modifiers;
                (there != *was).then_some(There::ExactModifiers(there))
            }
            Change::Hand { key, was, .. } => {
                let there = block.hand(*key);
                (there != *was).then_some(There::Hand(there))
            }
            Change::Keyboard { was: None, .. } => Some(There::Keyboard(true)),
            Change::Keyboard { now: None, .. } => {
                let rules = block.count();
                let plain = block.hands.is_empty()
                    && block.chord_time == USUAL_CHORD_TIME
                    && !block.exact_modifiers;
                (rules > 0 || !plain).then_some(There::More { rules })
            }
            Change::Keyboard { .. } => None,
        }
    }

    /// Makes a change for which [`Draft::there`] has nothing to say.
    pub fn make(&mut self, change: &Change) {
        let name = change.keyboard();
        let place = self.blocks.iter().position(|b| b.pattern == name);
        if let Change::Keyboard { was, now, .. } = change {
            return self.make_keyboard(name, place, was.as_ref(), now.as_ref());
        }
        let Some(block) = place.and_then(|at| self.blocks.get_mut(at)) else {
            return;
        };
        match change {
            Change::Rule { at, was, now } => block.set(at, was.as_ref(), now.as_ref()),
            Change::ChordTime { now, .. } => block.chord_time = *now,
            Change::ExactModifiers { now, .. } => block.exact_modifiers = *now,
            Change::Hand { key, now, .. } => {
                block.hands.retain(|(k, _)| k != key);
                block.hands.extend(now.map(|hand| (*key, hand)));
            }
            Change::Keyboard { .. } => {}
        }
    }

    fn make_keyboard(
        &mut self,
        name: &str,
        place: Option<usize>,
        was: Option<&KeyboardIs>,
        now: Option<&KeyboardIs>,
    ) {
        if was.is_some() && was == now {
            return;
        }
        let old = place.map(|at| self.blocks.remove(at));
        let Some(now) = now else { return };
        let next = now.before.as_ref();
        let said = next.and_then(|n| self.blocks.iter().position(|b| b.pattern == *n));
        let patterns = self.blocks.iter().map(|b| b.pattern.as_str());
        let at = said.unwrap_or_else(|| usual_keyboard(patterns, name));
        let block = old.unwrap_or_else(|| DraftBlock::new(name));
        self.blocks.insert(at, block);
    }

    pub fn keymap(self) -> Keymap {
        Keymap {
            layers: self.layers.names(),
            blocks: self.blocks.into_iter().map(DraftBlock::keymap).collect(),
        }
    }
}

/// `keymap` with `changes` made one after the other.
///
/// # Errors
///
/// The first change that is for something else than `keymap` says. Fit them
/// with [`super::rebase`] first if the keymap is another one than they began with.
pub fn apply(changes: &Changes, keymap: &Keymap) -> Result<Keymap, Unfit> {
    let mut draft = Draft::new(keymap, Layers::default());
    let renamed = Renamed::new(&changes.layers, &mut draft.layers);
    for (number, change) in changes.list.iter().enumerate() {
        let mut change = change.clone();
        renamed.change(&mut change);
        if let Some(there) = draft.there(&change) {
            return Err(Unfit {
                change: number,
                there,
                layers: draft.layers.names(),
            });
        }
        draft.make(&change);
    }
    Ok(draft.keymap())
}
