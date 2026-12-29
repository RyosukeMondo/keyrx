//! What cannot be meant, whichever form the configuration was written in.

use std::collections::{BTreeSet, HashMap};

use keyrx_engine::{Block, Key, Keymap, Modifier, Rule, Term};

use crate::limits::MOST_KEYS;
use crate::Problem;

/// Mistakes in what a configuration says, not in how it is written: rules that
/// can never apply because an earlier one is for the same case, and chords that
/// cannot be.
#[must_use]
pub fn check(keymap: &Keymap) -> Vec<Problem> {
    let mut problems = Vec::new();
    for block in &keymap.blocks {
        let mut cases: HashMap<Case, Vec<&Rule>> = HashMap::new();
        for rule in block.rules() {
            let alike = cases.entry(Case::of(rule)).or_default();
            let first = alike.iter().find(|r| same_case(r, rule)).copied();
            if first.is_none() {
                alike.push(rule);
            }
            if let Some(first) = first {
                let (line, keys) = (first.line, names(rule));
                problems.push(Problem {
                    line: rule.line,
                    message: format!("line {line} already says what {keys} does then"),
                });
            }
            if let Some(message) = wrong_chord(block, rule) {
                let line = rule.line;
                problems.push(Problem { line, message });
            }
        }
    }
    problems
}

fn wrong_chord(block: &Block, rule: &Rule) -> Option<String> {
    if !rule.is_chord() {
        return None;
    }
    let keys = names(rule);
    let count = |key: Key| rule.keys().filter(|k| *k == key).count();
    if let Some(twice) = rule.keys().find(|&k| count(k) > 1) {
        let name = twice.name().unwrap_or("a key");
        return Some(format!("{name} is twice in the chord {keys}"));
    }
    if rule.keys().count() > MOST_KEYS {
        return Some(format!("a chord has at most {MOST_KEYS} keys"));
    }
    if !rule.action.can_be_chord() {
        return Some(format!(
            "{keys} is a chord, which cannot be tapped and held or wait for the next key; \
             it can send keys, type, hold a layer or switch one"
        ));
    }
    (block.chord_time() == 0)
        .then(|| format!("0 ms for chords leaves no time to press {keys} together"))
}

/// Keys and conditions in a form that is equal for the same case, so that a rule
/// is compared with few others. Two languages are only told apart in their
/// first part here.
#[derive(PartialEq, Eq, Hash)]
struct Case(Vec<Key>, BTreeSet<Asked>);

#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Asked {
    Layer(u16, bool),
    Ime(bool),
    Language(String, bool),
    Device(String),
    App(BTreeSet<String>, bool),
    Held(Modifier, bool),
}

impl Case {
    fn of(rule: &Rule) -> Self {
        let mut keys: Vec<Key> = rule.keys().collect();
        keys.sort_unstable();
        let asked = rule.when.iter().map(|term| match term {
            Term::Layer(id, is) => Asked::Layer(id.0, *is),
            Term::Ime(is) => Asked::Ime(*is),
            Term::Language(tag, is) => {
                let first = tag.split('-').next().unwrap_or_default();
                Asked::Language(first.to_ascii_lowercase(), *is)
            }
            Term::Device(pattern) => Asked::Device(pattern.to_ascii_lowercase()),
            Term::App(names, is) => {
                let names = names.iter().map(|n| n.to_ascii_lowercase());
                Asked::App(names.collect(), *is)
            }
            Term::Held(modifier, is) => Asked::Held(*modifier, *is),
        });
        Self(keys, asked.collect())
    }
}

/// Whether both rules are for the same keys under the same conditions.
fn same_case(a: &Rule, b: &Rule) -> bool {
    let within = |a: &Rule, b: &Rule| a.when.iter().all(|t| b.when.iter().any(|u| t.same_as(u)));
    a.same_keys(b) && within(a, b) && within(b, a)
}

/// `Space`, or `J+K` for a chord.
pub fn names(rule: &Rule) -> String {
    let names = rule
        .keys()
        .map(|k| k.name().unwrap_or("a key without a name"));
    names.collect::<Vec<_>>().join("+")
}
