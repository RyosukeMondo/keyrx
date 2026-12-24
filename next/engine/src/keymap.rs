//! What the user asked for, in the form the engine reads.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{matches_pattern, same_language, Hand, Key, Micros};

/// Index into [`Keymap::layers`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct LayerId(pub u16);

/// Index into [`Block::rules`] of the device's block.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct RuleId(pub u32);

/// One requirement of a rule. A rule applies when all its terms hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Term {
    /// The layer is on (`true`) or off (`false`).
    Layer(LayerId, bool),
    /// The input method is on or off.
    Ime(bool),
    /// The input language is (or is not) this one, e.g. `ja`.
    Language(String, bool),
    /// The keyboard matches this pattern.
    Device(String),
}

/// From when on a key counts as held, unless the user says otherwise.
pub const USUAL_LIMIT: Micros = 200_000;

/// What a held tap-hold key does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    Layer(LayerId),
    Key(Key),
}

/// Whether typing another key can turn a tap-hold key into a hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Typing {
    /// Pressing and releasing another key meanwhile makes it a hold.
    Decides,
    /// Only the time decides.
    Ignored,
    /// A key of the other hand decides like [`Typing::Decides`]. One of the same
    /// hand that types something makes it a tap: at once, unless it could be
    /// held together with this one (a modifier, layer or tap-hold key), then
    /// when it is released.
    OtherHand,
}

/// What a key does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    /// Press these together while the key is down; release in reverse.
    Keys(Vec<Key>),
    /// Type these one after another.
    Type(Vec<Key>),
    /// The layer is on while the key is down.
    Layer(LayerId),
    /// Each press switches the layer on or off.
    Toggle(LayerId),
    /// One thing when tapped, another when held.
    TapHold {
        tap: Option<Key>,
        hold: Hold,
        limit: Micros,
        typing: Typing,
        /// Pressed sooner than this after something was typed, it is a tap at
        /// once: somebody is in the middle of a word. 0 = never.
        pause: Micros,
    },
    /// A tapped modifier applies to the next key only, if that is pressed
    /// within `timeout` (0 = whenever). Held for `limit` or longer, used
    /// meanwhile, or pressed a second time it is an ordinary modifier.
    Once {
        modifier: Key,
        timeout: Micros,
        limit: Micros,
    },
}

impl Action {
    /// Whether the key only types something: it is over when it is released,
    /// and no other key asks for it.
    #[must_use]
    pub fn only_types(&self) -> bool {
        match self {
            Self::Keys(keys) | Self::Type(keys) => keys.iter().any(|k| !k.is_modifier()),
            Self::Layer(_) | Self::Toggle(_) | Self::TapHold { .. } | Self::Once { .. } => false,
        }
    }
}

impl Term {
    /// Whether both always hold together, however they are written.
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Language(a, is), Self::Language(b, too)) => is == too && same_language(a, b),
            (Self::Device(a), Self::Device(b)) => a.eq_ignore_ascii_case(b),
            _ => self == other,
        }
    }
}

/// One line of the user's configuration.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rule {
    pub key: Key,
    pub when: Vec<Term>,
    pub action: Action,
    /// Line in the source file, 0 if unknown.
    pub line: u32,
}

/// The rules for the keyboards matching `pattern`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Block {
    pub pattern: String,
    rules: Vec<Rule>,
    /// `(key, rules in the order they are tried)`, sorted by key.
    order: Vec<(Key, Vec<RuleId>)>,
    /// Keys whose hand is not the usual one.
    hands: Vec<(Key, Hand)>,
}

impl Keymap {
    /// The longest `pause` of a rule: how long the last key typed matters.
    #[must_use]
    pub fn longest_pause(&self) -> Micros {
        let rules = self.blocks.iter().flat_map(|b| &b.rules);
        let pauses = rules.map(|r| match r.action {
            Action::TapHold { pause, .. } => pause,
            _ => 0,
        });
        pauses.max().unwrap_or(0)
    }
}

/// A whole configuration.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Keymap {
    pub blocks: Vec<Block>,
    pub layers: Vec<String>,
}

impl Block {
    /// Orders `rules` for lookup: a rule with more specific conditions comes
    /// before a more general one; otherwise the order written is kept.
    #[must_use]
    pub fn new(pattern: String, rules: Vec<Rule>) -> Self {
        let mut order: Vec<(Key, Vec<RuleId>)> = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            let id = RuleId(u32::try_from(index).unwrap_or(u32::MAX));
            let slot = match order.binary_search_by_key(&rule.key, |(key, _)| *key) {
                Ok(at) => order.get_mut(at),
                Err(at) => {
                    order.insert(at, (rule.key, Vec::new()));
                    order.get_mut(at)
                }
            };
            let Some((_, tried)) = slot else { continue };
            let at = tried
                .iter()
                .position(|other| {
                    rules
                        .get(other.0 as usize)
                        .is_some_and(|other| more_general(&other.when, &rule.when))
                })
                .unwrap_or(tried.len());
            tried.insert(at, id);
        }
        Self {
            pattern,
            rules,
            order,
            hands: Vec::new(),
        }
    }

    /// Says which hand types some keys, where [`Hand::usual`] is not right.
    #[must_use]
    pub fn with_hands(mut self, hands: Vec<(Key, Hand)>) -> Self {
        self.hands = hands;
        self
    }

    /// What [`Block::with_hands`] was told.
    #[must_use]
    pub fn hands(&self) -> &[(Key, Hand)] {
        &self.hands
    }

    /// The hand that types `key`.
    #[must_use]
    pub fn hand(&self, key: Key) -> Hand {
        let own = self.hands.iter().find(|(k, _)| *k == key);
        own.map_or_else(|| Hand::usual(key), |&(_, hand)| hand)
    }

    /// Whether it is for a keyboard known by `names`.
    #[must_use]
    pub fn is_for(&self, names: &[String]) -> bool {
        let matches = |name: &String| matches_pattern(name, &self.pattern);
        self.pattern == "*" || names.iter().any(matches)
    }

    #[must_use]
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    #[must_use]
    pub fn rule(&self, id: RuleId) -> Option<&Rule> {
        self.rules.get(id.0 as usize)
    }

    /// Rules for `key`, in the order they are tried.
    pub fn candidates(&self, key: Key) -> impl Iterator<Item = (RuleId, &Rule)> {
        self.order
            .binary_search_by_key(&key, |(key, _)| *key)
            .ok()
            .and_then(|at| self.order.get(at))
            .into_iter()
            .flat_map(|(_, ids)| ids)
            .filter_map(|&id| Some((id, self.rule(id)?)))
    }
}

/// `general` holds whenever `specific` does, and not the other way round.
fn more_general(general: &[Term], specific: &[Term]) -> bool {
    general.iter().all(|t| specific.contains(t)) && !specific.iter().all(|t| general.contains(t))
}
