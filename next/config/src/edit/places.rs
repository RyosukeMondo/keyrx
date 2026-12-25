//! In which part of the text each rule of a keyboard belongs, so that rules for
//! the same key are tried in the right order.

use std::collections::BTreeSet;

use keyrx_engine::{Action, Key, Rule, Term};

use super::block::{id_of, Editor};
use super::layout::Entries;
use super::EditError;
use crate::change::{usual_rule, when_of, When};

/// A block of conditions, in the text or new. The first one of a keyboard is
/// for the keys without conditions, even if the text has none.
pub struct Section {
    when: When,
    pub terms: Vec<Term>,
    /// Its number among the `[[keyboard.when]]` of the text.
    pub existing: Option<usize>,
    /// The order in the text: even for the ones that are there. New ones with
    /// the same number are in the order of the list.
    pub order: usize,
    /// The keys that have a rule here, afterwards.
    pub keys: BTreeSet<Vec<Key>>,
    /// How many rules the text has before those here.
    pub first: usize,
    /// The entries that go.
    pub goes: Vec<usize>,
    pub new: Vec<Rule>,
}

/// A rule that stays where it is, and what it does before and after.
pub struct Stays {
    pub section: usize,
    pub entry: usize,
    pub was: Rule,
    pub now: Action,
}

impl Section {
    fn new(terms: &[Term], existing: Option<usize>, order: usize) -> Self {
        Self {
            when: when_of(terms),
            terms: terms.to_vec(),
            existing,
            order,
            keys: BTreeSet::new(),
            first: 0,
            goes: Vec::new(),
            new: Vec::new(),
        }
    }

    pub fn entries<'e, 'd>(&self, editor: &Editor<'e, '_, 'd>) -> Option<&'e Entries<'d>> {
        match self.existing {
            Some(n) => editor.at.whens.get(n).map(|w| &w.keys),
            None if self.order == 0 => editor.at.keys.as_ref(),
            None => None,
        }
    }

    /// `[[keyboard.when]]` has to be written for it.
    pub fn is_new(&self) -> bool {
        self.existing.is_none() && self.order > 0 && !self.new.is_empty()
    }
}

/// Every rule in its place: the sections, and the rules that stay but do
/// something else. An entry of those can still be among the ones that go.
pub fn place(editor: &Editor) -> Result<(Vec<Section>, Vec<Stays>), EditError> {
    let whens = editor.at.whens.iter().enumerate();
    let whens = whens.map(|(n, w)| Section::new(&w.terms, Some(n), 2 * n + 2));
    let base = Section::new(&[], None, 0);
    let mut sections: Vec<Section> = std::iter::once(base).chain(whens).collect();
    let mut stay = Vec::new();
    let mut left = BTreeSet::new();
    let lost = || EditError::NotInPlace("a rule was not found in the text".into());
    let mut rules = editor.sides.read.rules().iter().enumerate();
    for (at, section) in sections.iter_mut().enumerate() {
        let count = section.entries(editor).map_or(0, |e| e.list.len());
        for n in 0..count {
            let (number, rule) = rules.next().ok_or_else(lost)?;
            section.first = number - n;
            let id = id_of(rule);
            let tried = editor.sides.to.rules.get(&id.0);
            let now = tried.and_then(|t| t.iter().find(|r| r.when == id.1));
            let Some(now) = now.filter(|_| !editor.sides.moved.contains(&id)) else {
                section.goes.push(n);
                continue;
            };
            if now.rule.action != rule.action {
                stay.push(Stays {
                    section: at,
                    entry: n,
                    was: rule.clone(),
                    now: now.rule.action.clone(),
                });
            }
            section.keys.insert(id.0.clone());
            left.insert(id);
        }
    }
    if rules.next().is_some() {
        return Err(lost());
    }
    for (keys, tried) in &editor.sides.to.rules {
        let new = tried
            .iter()
            .filter(|r| !left.contains(&(keys.clone(), r.when.clone())));
        let new: Vec<&Rule> = new.map(|r| &r.rule).collect();
        if new
            .iter()
            .all(|rule| put_in(editor, &mut sections, keys, rule))
            && in_order(editor, &sections, keys, None)
        {
            continue;
        }
        // Not between the ones that are there, or these change places when
        // another goes: then all for these keys anew.
        take_all(editor, &mut sections, keys);
        let base = sections.first().is_some_and(|s| s.keys.contains(keys));
        let mut all = tried
            .iter()
            .map(|r| &r.rule)
            .filter(|r| !(base && r.when.is_empty()));
        if !all.all(|rule| put_in(editor, &mut sections, keys, rule)) {
            let text = "the order in which the rules for a key are tried".to_owned();
            return Err(EditError::NotInPlace(text));
        }
    }
    Ok((sections, stay))
}

/// All rules for `keys` go but the one without conditions: that is the last one
/// tried wherever it is.
fn take_all(editor: &Editor, sections: &mut [Section], keys: &[Key]) {
    let read = editor.sides.read.rules();
    let asks = |s: &&mut Section| !s.when.is_empty() && s.keys.contains(keys);
    for section in sections.iter_mut().filter(asks) {
        section.keys.remove(keys);
        section.new.retain(|r| id_of(r).0 != keys);
        let count = section.entries(editor).map_or(0, |e| e.list.len());
        for n in 0..count {
            let rule = read.get(section.first + n);
            let same = rule.is_some_and(|r| id_of(r).0 == keys);
            if same && !section.goes.contains(&n) {
                section.goes.push(n);
            }
        }
    }
}

/// Puts a rule where it is tried when it shall be, if there is such a place.
/// The ones that are tried before it are in their places already.
fn put_in(editor: &Editor, sections: &mut Vec<Section>, keys: &[Key], rule: &Rule) -> bool {
    let when = when_of(&rule.when);
    let free = |s: &Section| s.when == when && !s.keys.contains(keys);
    let old = (0..sections.len()).rev().find(|&n| {
        let section = sections.get(n);
        section.is_some_and(|s| {
            free(s) && in_order(editor, sections, keys, Some(((s.order, n), rule)))
        })
    });
    if let Some(section) = old.and_then(|n| sections.get_mut(n)) {
        section.keys.insert(keys.to_vec());
        section.new.push(rule.clone());
        return true;
    }
    if rule.when.is_empty() {
        return false;
    }
    // At the end, or before one with a rule for the same keys.
    let last = 2 * editor.at.whens.len() + 1;
    let others = sections.iter().filter(|s| s.keys.contains(keys));
    let before = others.filter_map(|s| s.order.checked_sub(1).filter(|o| o % 2 == 1));
    let mut places = std::iter::once(last).chain(before);
    let next = sections.len();
    let place = places.find(|&order| in_order(editor, sections, keys, Some(((order, next), rule))));
    let Some(order) = place else { return false };
    let mut section = Section::new(&rule.when, None, order);
    section.keys.insert(keys.to_vec());
    section.new.push(rule.clone());
    sections.push(section);
    true
}

/// Whether the rules for `keys` are tried in the right order, with `new` put at
/// its place.
fn in_order(
    editor: &Editor,
    sections: &[Section],
    keys: &[Key],
    new: Option<((usize, usize), &Rule)>,
) -> bool {
    let mut here: Vec<((usize, usize), When, &[Term])> = Vec::new();
    for (n, s) in sections.iter().enumerate() {
        if s.keys.contains(keys) {
            here.push(((s.order, n), s.when.clone(), &s.terms));
        }
    }
    if let Some((place, rule)) = new {
        here.push((place, when_of(&rule.when), &rule.when));
    }
    here.sort_by_key(|(place, ..)| *place);
    let mut tried: Vec<(&When, &[Term])> = Vec::new();
    for (_, when, terms) in &here {
        let at = usual_rule(tried.iter().map(|t| t.1), terms);
        tried.insert(at, (when, terms));
    }
    let wanted = editor.sides.to.rules.get(keys);
    let mut wanted = wanted.into_iter().flatten();
    tried
        .iter()
        .all(|(when, _)| wanted.any(|r| r.when == **when))
}
