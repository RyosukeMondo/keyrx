//! What is allowed in a file but probably not meant.

use keyrx_engine::{Action, Hold, Keymap, LayerId, Rule, Term};

use crate::Problem;

/// Layers that a key switches but no rule asks for, and rules for "layer off"
/// about a layer that is never on.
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
        let (line, message) = match (switch, asked) {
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
    notes.sort_by_key(|n| n.line);
    notes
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
