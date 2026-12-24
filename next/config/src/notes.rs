//! What is allowed in a file but probably not meant.

use keyrx_engine::{same_language, Action, Hold, Keymap, LayerId, Rule, Term};

use crate::Problem;

/// Layers that a key switches but no rule asks for, rules for "layer off"
/// about a layer that is never on, conditions that exclude each other, and taps
/// that cannot happen.
#[must_use]
pub fn notes(keymap: &Keymap) -> Vec<Problem> {
    let rules = || keymap.blocks.iter().flat_map(|b| b.rules());
    let mut notes = Vec::new();
    for (id, name) in (0..).map(LayerId).zip(&keymap.layers) {
        let switch = rules().find(|r| switches(r) == Some(id));
        let asks = |r: &&Rule| {
            r.when
                .iter()
                .any(|t| matches!(t, Term::Layer(l, _) if *l == id))
        };
        let asked = rules().find(asks);
        let needs = |r: &Rule| r.when.contains(&Term::Layer(id, true));
        let mut switching = rules().filter(|r| switches(r) == Some(id));
        let (line, message) = match (switch, asked) {
            (Some(rule), Some(_)) if switching.all(needs) => (
                rule.line,
                format!("layer \"{name}\" is only switched on by keys on that layer, so never"),
            ),
            (Some(rule), None) => (
                rule.line,
                format!("no rule is for layer \"{name}\", so switching it does nothing"),
            ),
            (None, Some(rule)) => (
                rule.line,
                format!("no key switches on layer \"{name}\", so it is always off"),
            ),
            _ => continue,
        };
        notes.push(Problem { line, message });
    }
    // Rules of one block of conditions have the same ones: one note is enough.
    let mut last: Option<&Rule> = None;
    for rule in rules() {
        if last.is_none_or(|l| l.when != rule.when) && contradicts(&rule.when) {
            let message = "all conditions must hold at once, and these never do".into();
            let line = rule.line;
            notes.push(Problem { line, message });
        }
        last = Some(rule);
        let message = match rule.action {
            Action::TapHold {
                tap: Some(_),
                limit: 0,
                ..
            } => "after = 0 is a hold at once, so it can never be tapped",
            Action::Once { limit: 0, .. } => {
                "after = 0 is never a tap, so the modifier never waits for the next key"
            }
            _ => continue,
        };
        notes.push(Problem {
            line: rule.line,
            message: message.into(),
        });
    }
    notes.sort_by_key(|n| n.line);
    notes
}

/// A layer both on and off, or two different languages.
fn contradicts(when: &[Term]) -> bool {
    when.iter().any(|a| {
        when.iter().any(|b| match (a, b) {
            (Term::Layer(a, true), Term::Layer(b, false)) => a == b,
            (Term::Language(a, true), Term::Language(b, is)) => same_language(a, b) != *is,
            _ => false,
        })
    })
}

/// The layer a rule can switch on.
fn switches(rule: &Rule) -> Option<LayerId> {
    match rule.action {
        Action::Layer(id)
        | Action::Toggle(id)
        | Action::TapHold {
            hold: Hold::Layer(id),
            ..
        } => Some(id),
        _ => None,
    }
}
