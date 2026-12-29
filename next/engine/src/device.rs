//! One keyboard: what it is called and which rules are for it.

use alloc::vec::Vec;

use crate::keymap::{Action, Block, Keymap, Term};
use crate::keys::Keys;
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

/// What the host told about the computer, used by conditions.
#[derive(Clone, Debug, Default)]
pub struct Computer {
    pub ime: Ime,
    /// The names of the application in front, empty if there is none; `None`
    /// while it is unknown.
    pub app: Option<Vec<alloc::string::String>>,
}

/// Everything a condition can ask for, except the keyboard.
#[derive(Clone, Copy)]
pub struct Now<'n> {
    pub layers: &'n Layers,
    pub computer: &'n Computer,
    pub keys: &'n Keys,
}

impl Computer {
    /// Whether it is known if `term` holds.
    pub const fn knows(&self, term: &Term) -> bool {
        self.app.is_some() || !matches!(term, Term::App(..))
    }
}

/// Whether one of `names` matches `pattern`.
fn known_as(names: &[alloc::string::String], pattern: &str) -> bool {
    names.iter().any(|n| glob::matches(n, pattern))
}

impl Device {
    pub fn new(keymap: &Keymap, names: Vec<alloc::string::String>) -> Self {
        let block = keymap.blocks.iter().position(|b| b.is_for(&names));
        Self { block, names }
    }

    /// The first term of a rule that does not hold.
    pub fn failing_term(&self, when: &[Term], now: Now) -> Option<usize> {
        let Now {
            layers,
            computer,
            keys,
        } = now;
        when.iter().position(|term| !match term {
            Term::Layer(id, on) => layers.is_on(*id) == *on,
            Term::Ime(on) => computer.ime.on == *on,
            Term::Language(tag, is) => same_language(&computer.ime.language, tag) == *is,
            Term::Device(pattern) => known_as(&self.names, pattern),
            Term::App(patterns, is) => computer
                .app
                .as_ref()
                .is_some_and(|app| patterns.iter().any(|p| known_as(app, p)) == *is),
            Term::Held(modifier, is) => keys.holds(*modifier) == *is,
        })
    }

    /// The rule that applies to `key` now.
    pub fn rule_for<'k>(
        &self,
        block: &'k Block,
        key: Key,
        now: Now,
        mut skipped: impl FnMut(RuleId, usize),
    ) -> Option<(RuleId, &'k Action)> {
        block
            .candidates(key)
            .find_map(|(id, rule)| match self.failing_term(&rule.when, now) {
                None => Some((id, &rule.action)),
                Some(term) => {
                    skipped(id, term);
                    None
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
