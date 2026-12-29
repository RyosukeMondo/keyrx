//! What is allowed in a file but probably not meant.

use keyrx_engine::{
    matches_pattern, same_language, Action, Hand, Hold, Keymap, LayerId, Rule, Term, Typing,
};

use crate::check::names;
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
        let message = match &rule.action {
            Action::TapHold {
                typing: Typing::OtherHand,
                ..
            } if either(keymap, rule) => {
                "this key belongs to neither hand, so typing = \"other_hand\" is the same as \"decides\""
            }
            Action::TapHold {
                tap, limit: 0, ..
            } if !tap.is_empty() => "after = 0 is a hold at once, so it can never be tapped",
            Action::TapHold {
                tap, pause: 1.., ..
            } if tap.is_empty() => "without a tap key, pause means that nothing happens in the middle of typing",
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
    let asks = |r: &Rule| {
        let Action::TapHold { typing, .. } = r.action else {
            return false;
        };
        typing == Typing::OtherHand
    };
    let told = keymap.blocks.iter().any(|b| !b.hands().is_empty());
    if told && !rules().any(asks) {
        let message =
            "no key has typing = \"other_hand\", so saying which hand types a key does nothing";
        notes.push(Problem {
            line: 0,
            message: message.into(),
        });
    }
    for block in &keymap.blocks {
        for (_, short) in block.chords() {
            let inside = |long: &Rule| short.keys().all(|k| long.keys().any(|l| l == k));
            let mut others = block.chords().map(|(_, r)| r);
            let longer = others.find(|r| r.with.len() > short.with.len() && inside(r));
            if let Some(longer) = longer {
                let (short_keys, long_keys) = (names(short), names(longer));
                let ms = block.chord_time() / 1000;
                notes.push(Problem {
                    line: short.line,
                    message: format!(
                        "{short_keys} is also the beginning of {long_keys} (line {}), so it \
                         comes up to {ms} ms after the first key",
                        longer.line
                    ),
                });
            }
        }
    }
    notes.sort_by_key(|n| n.line);
    notes
}

/// Whether the key of `rule` belongs to neither hand on its keyboard.
fn either(keymap: &Keymap, rule: &Rule) -> bool {
    let mut blocks = keymap.blocks.iter();
    let own = blocks.find(|b| b.rules().iter().any(|r| core::ptr::eq(r, rule)));
    own.is_some_and(|b| b.hand(rule.key) == Hand::Either)
}

/// A layer both on and off, two different languages, or an application that is
/// also excluded.
fn contradicts(when: &[Term]) -> bool {
    when.iter().any(|a| {
        when.iter().any(|b| match (a, b) {
            (Term::Layer(a, true), Term::Layer(b, false)) => a == b,
            (Term::Held(a, true), Term::Held(b, false)) => a == b,
            (Term::Language(a, true), Term::Language(b, is)) => same_language(a, b) != *is,
            (Term::App(these, true), Term::App(not, false)) => {
                let excluded = |app: &String| not.iter().any(|n| matches_pattern(app, n));
                these.iter().all(excluded)
            }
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
