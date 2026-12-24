//! What the engine remembers about one keyboard.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::keymap::{Action, Block, Keymap, Term, Typing};
use crate::{glob, Key, LayerId, Micros, RuleId};

/// A key event of this keyboard.
#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub at: Micros,
    pub key: Key,
    pub press: bool,
}

/// What a key that is down has done so far, and so what its release undoes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Did {
    /// These outputs are down.
    Keys(Vec<Key>),
    /// This layer is on.
    Layer(LayerId),
    /// Nothing to undo.
    Nothing,
    /// A tap-hold key that is not decided yet.
    Undecided {
        since: Micros,
        limit: Micros,
        typing: Typing,
    },
    /// A one-shot modifier; `used` once something was typed with it.
    /// `turn` counts such keys in the order they were pressed.
    Once {
        modifier: Key,
        used: bool,
        turn: u32,
    },
}

/// A physical key that is down.
#[derive(Clone, Debug)]
pub struct Down {
    pub key: Key,
    pub rule: Option<RuleId>,
    pub did: Did,
}

/// A one-shot modifier waiting for the next key.
#[derive(Clone, Copy, Debug)]
pub struct Latch {
    pub key: Key,
    pub modifier: Key,
    pub since: Micros,
    pub timeout: Micros,
    pub turn: u32,
}

/// One keyboard.
#[derive(Clone, Debug, Default)]
pub struct Device {
    /// The block of the keymap this keyboard uses, if any matches.
    pub block: Option<usize>,
    /// Names, serial number, path: whatever patterns are matched against.
    pub names: Vec<alloc::string::String>,
    /// Keys that are down, in the order they were pressed.
    pub down: Vec<Down>,
    /// Events held back until every tap-hold key is decided.
    pub waiting: VecDeque<KeyEvent>,
    /// In the order their keys were pressed.
    pub latches: Vec<Latch>,
    /// The next [`Did::Once`] turn.
    pub turn: u32,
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
        Self {
            block,
            names,
            ..Self::default()
        }
    }

    /// The tap-hold key that is not decided yet. There is at most one: a key
    /// pressed while one is undecided waits.
    pub fn undecided(&self) -> Option<&Down> {
        self.down
            .iter()
            .find(|d| matches!(d.did, Did::Undecided { .. }))
    }

    /// [`Device::undecided`] with its place in `down`.
    pub fn undecided_at(&self) -> Option<(usize, Down)> {
        let mut down = self.down.iter().cloned().enumerate();
        down.find(|(_, d)| matches!(d.did, Did::Undecided { .. }))
    }

    /// Whether typing may decide the undecided key.
    pub fn typing_decides(&self) -> bool {
        self.undecided().is_some_and(|d| {
            matches!(
                d.did,
                Did::Undecided {
                    typing: Typing::Decides,
                    ..
                }
            )
        })
    }

    /// When something happens by itself next.
    pub fn next_deadline(&self) -> Option<Micros> {
        let holds = self.down.iter().filter_map(|d| match d.did {
            Did::Undecided { since, limit, .. } => Some(since.saturating_add(limit)),
            _ => None,
        });
        let latches = self
            .latches
            .iter()
            .filter(|l| l.timeout > 0)
            .map(|l| l.since.saturating_add(l.timeout));
        holds.chain(latches).min()
    }

    /// The first term of a rule that does not hold.
    pub fn failing_term(&self, when: &[Term], layers: &[bool], ime: &Ime) -> Option<usize> {
        when.iter().position(|term| !match term {
            Term::Layer(id, on) => layers.get(usize::from(id.0)).copied() == Some(*on),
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
        layers: &[bool],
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
fn same_language(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    !short.is_empty()
        && long
            .get(..short.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(short))
        && matches!(long.as_bytes().get(short.len()), None | Some(b'-'))
}
