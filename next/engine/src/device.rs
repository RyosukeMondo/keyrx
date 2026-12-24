//! One keyboard: what it is called and which rules are for it.

use alloc::vec::Vec;

use crate::keymap::{Action, Block, Keymap, Term};
use crate::layers::Layers;
use crate::{glob, Key, RuleId};

/// One keyboard.
#[derive(Clone, Debug, Default)]
pub struct Device {
    /// The block of the keymap this keyboard uses, if any matches.
    pub block: Option<usize>,
    /// Names, serial number, path: whatever patterns are matched against.
    pub names: Vec<alloc::string::String>,
}

/// Input method state, used by conditions.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ime {
    pub on: bool,
    pub language: alloc::string::String,
}

impl Device {
    pub fn new(keymap: &Keymap, names: Vec<alloc::string::String>) -> Self {
        let block = keymap
            .blocks
            .iter()
            .position(|b| b.pattern == "*" || names.iter().any(|n| glob::matches(n, &b.pattern)));
        Self { block, names }
    }

    /// The first term of a rule that does not hold.
    pub fn failing_term(&self, when: &[Term], layers: &Layers, ime: &Ime) -> Option<usize> {
        when.iter().position(|term| !match term {
            Term::Layer(id, on) => layers.is_on(*id) == *on,
            Term::Ime(on) => ime.on == *on,
            Term::Language(tag, is) => same_language(&ime.language, tag) == *is,
            Term::Device(pattern) => self.names.iter().any(|n| glob::matches(n, pattern)),
        })
    }

    /// The rule that applies to `key` now.
    pub fn rule_for<'k>(
        &self,
        block: &'k Block,
        key: Key,
        layers: &Layers,
        ime: &Ime,
        mut skipped: impl FnMut(RuleId, usize),
    ) -> Option<(RuleId, &'k Action)> {
        block.candidates(key).find_map(|(id, rule)| {
            match self.failing_term(&rule.when, layers, ime) {
                None => Some((id, &rule.action)),
                Some(term) => {
                    skipped(id, term);
                    None
                }
            }
        })
    }
}

/// `ja` and `ja-JP` are the same language; an unknown one matches nothing.
pub fn same_language(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    !short.is_empty()
        && long
            .get(..short.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(short))
        && matches!(long.as_bytes().get(short.len()), None | Some(b'-'))
}
