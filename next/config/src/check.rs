//! What cannot be meant, whichever form the configuration was written in.

use keyrx_engine::{Key, Keymap, Rule};

use crate::Problem;

/// Mistakes in what a configuration says, not in how it is written: rules that
/// can never apply because an earlier one is for the same case.
#[must_use]
pub fn check(keymap: &Keymap) -> Vec<Problem> {
    let mut problems = Vec::new();
    for block in &keymap.blocks {
        for (at, rule) in block.rules().iter().enumerate() {
            let mut before = block.rules().iter().take(at);
            if let Some(first) = before.find(|r| same_case(r, rule)) {
                let (line, key) = (first.line, name(rule.key));
                problems.push(Problem {
                    line: rule.line,
                    message: format!("line {line} already says what {key} does then"),
                });
            }
        }
    }
    problems
}

/// Whether both rules are for one key under the same conditions.
fn same_case(a: &Rule, b: &Rule) -> bool {
    let within = |a: &Rule, b: &Rule| a.when.iter().all(|t| b.when.iter().any(|u| t.same_as(u)));
    a.key == b.key && within(a, b) && within(b, a)
}

fn name(key: Key) -> &'static str {
    key.name().unwrap_or("a key without a name")
}
