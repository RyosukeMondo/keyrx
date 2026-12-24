//! What cannot be meant, whichever form the configuration was written in.

use keyrx_engine::{Block, Key, Keymap, Rule};

use crate::Problem;

/// More fingers than a chord can have.
pub const MOST_KEYS: usize = 10;

/// Mistakes in what a configuration says, not in how it is written: rules that
/// can never apply because an earlier one is for the same case, and chords that
/// cannot be.
#[must_use]
pub fn check(keymap: &Keymap) -> Vec<Problem> {
    let mut problems = Vec::new();
    for block in &keymap.blocks {
        for (at, rule) in block.rules().iter().enumerate() {
            let mut before = block.rules().iter().take(at);
            if let Some(first) = before.find(|r| same_case(r, rule)) {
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
