//! What the user asked for, in the form the engine reads.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{matches_pattern, same_language, Hand, Key, Micros, Modifier};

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
    /// One of these patterns matches the application in front (`true`), or
    /// none does (`false`). While the application is unknown neither holds:
    /// a rule may not act where it is not known to be allowed.
    App(Vec<String>, bool),
    /// The user holds (or does not hold) this modifier: a key that does nothing
    /// else, or one that waits for the next key. The modifier of a combination
    /// such as `LCtrl+C` is not held by the user.
    Held(Modifier, bool),
}

/// The limit of a tap-hold key that no time makes a hold.
pub const NEVER: Micros = Micros::MAX;

/// From when on a key counts as held, unless the user says otherwise.
pub const USUAL_LIMIT: Micros = 200_000;

/// How soon the keys of a chord follow each other, unless the user says
/// otherwise.
pub const USUAL_CHORD_TIME: Micros = 50_000;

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
    /// Pressing another key makes it a hold at once. Of two such keys for
    /// layers that are down together, with nothing pressed after them, the one
    /// released first is tapped and the other held: rolling over them is typing.
    AtOnce,
    /// Only the time decides.
    Ignored,
    /// A key of the other hand decides like [`Typing::Decides`]. One of the same
    /// hand that types something makes it a tap, if no key of the other hand
    /// was pressed before: at once, unless it could be held together with this
    /// one (a modifier, layer or tap-hold key), then when it is released.
    OtherHand,
}

/// What a key does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    /// Press these together while the key is down; release in reverse.
    Keys(Vec<Key>),
    /// The same, with every Shift up meanwhile that is held.
    Unshifted(Vec<Key>),
    /// Type these one after another.
    Type(Vec<Key>),
    /// The layer is on while the key is down.
    Layer(LayerId),
    /// Each press switches the layer on or off.
    Toggle(LayerId),
    /// One thing when tapped, another when held.
    TapHold {
        /// Typed together; nothing if there is none.
        tap: Vec<Key>,
        hold: Hold,
        /// Held as long as this, it is a hold: [`NEVER`] if no time makes it one.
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
    /// Whether a chord can do it. Tapping and holding, and waiting for the next
    /// key, are for single keys: a chord is decided already.
    #[must_use]
    pub fn can_be_chord(&self) -> bool {
        !matches!(self, Self::TapHold { .. } | Self::Once { .. })
    }

    /// Whether the key only types something: it is over when it is released,
    /// and no other key asks for it.
    #[must_use]
    pub fn only_types(&self) -> bool {
        match self {
            Self::Keys(keys) | Self::Unshifted(keys) | Self::Type(keys) => {
                keys.iter().any(|k| !k.is_modifier())
            }
            Self::Layer(_) | Self::Toggle(_) | Self::TapHold { .. } | Self::Once { .. } => false,
        }
    }
}

impl Term {
    /// Whether both say the same, in small or large letters.
    fn alike(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Language(a, is), Self::Language(b, too)) => {
                is == too && a.eq_ignore_ascii_case(b)
            }
            _ => self.same_as(other),
        }
    }

    /// Whether both always hold together, however they are written.
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Language(a, is), Self::Language(b, too)) => is == too && same_language(a, b),
            (Self::Device(a), Self::Device(b)) => a.eq_ignore_ascii_case(b),
            (Self::App(a, is), Self::App(b, too)) => {
                let within = |a: &[String], b: &[String]| {
                    a.iter()
                        .all(|a| b.iter().any(|b| a.eq_ignore_ascii_case(b)))
                };
                is == too && within(a, b) && within(b, a)
            }
            _ => self == other,
        }
    }
}

/// One line of the user's configuration.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rule {
    pub key: Key,
    /// For a chord: the other keys that are pressed together with `key`.
    pub with: Vec<Key>,
    pub when: Vec<Term>,
    pub action: Action,
    /// Line in the source file, 0 if unknown.
    pub line: u32,
}

impl Rule {
    /// All its keys: one, or those of a chord.
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        core::iter::once(self.key).chain(self.with.iter().copied())
    }

    #[must_use]
    pub fn is_chord(&self) -> bool {
        !self.with.is_empty()
    }

    /// Whether both are for the same key or the same chord.
    #[must_use]
    pub fn same_keys(&self, other: &Self) -> bool {
        self.with.len() == other.with.len() && self.keys().all(|k| other.keys().any(|o| o == k))
    }
}

/// The rules for the keyboards matching `pattern`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Block {
    pub pattern: String,
    rules: Vec<Rule>,
    /// `(key, rules in the order they are tried)`, sorted by key.
    order: Vec<(Key, Vec<RuleId>)>,
    /// Rules for chords, in the order they are tried.
    chords: Vec<RuleId>,
    /// The keys of a chord are pressed within this time.
    chord_time: Micros,
    /// Keys whose hand is not the usual one.
    hands: Vec<(Key, Hand)>,
    exact_modifiers: bool,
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
        let mut chords = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            let id = RuleId(u32::try_from(index).unwrap_or(u32::MAX));
            if rule.is_chord() {
                if rule.action.can_be_chord() {
                    insert(&mut chords, id, &rules);
                }
                continue;
            }
            let slot = match order.binary_search_by_key(&rule.key, |(key, _)| *key) {
                Ok(at) => order.get_mut(at),
                Err(at) => {
                    order.insert(at, (rule.key, Vec::new()));
                    order.get_mut(at)
                }
            };
            let Some((_, tried)) = slot else { continue };
            insert(tried, id, &rules);
        }
        Self {
            pattern,
            rules,
            order,
            chords,
            chord_time: USUAL_CHORD_TIME,
            hands: Vec::new(),
            exact_modifiers: false,
        }
    }

    /// Sends every key with exactly the modifiers it is written with and those
    /// the user holds, whatever other combinations are still down. The
    /// modifiers of a combination then stay down until another key wants them
    /// up or no key is down: `LAlt+Tab` pressed again and again goes on
    /// switching windows.
    #[must_use]
    pub fn with_exact_modifiers(mut self, exact: bool) -> Self {
        self.exact_modifiers = exact;
        self
    }

    /// What [`Block::with_exact_modifiers`] was told.
    #[must_use]
    pub fn exact_modifiers(&self) -> bool {
        self.exact_modifiers
    }

    /// How soon after the first key the last one of a chord has to follow.
    #[must_use]
    pub fn with_chord_time(mut self, time: Micros) -> Self {
        self.chord_time = time;
        self
    }

    #[must_use]
    pub fn chord_time(&self) -> Micros {
        self.chord_time
    }

    /// The rules for chords, in the order they are tried.
    pub fn chords(&self) -> impl Iterator<Item = (RuleId, &Rule)> {
        let rules = self.chords.iter();
        rules.filter_map(|&id| Some((id, self.rule(id)?)))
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

/// Puts rule `id` into `tried`: before the first one for the same keys whose
/// conditions are more general.
fn insert(tried: &mut Vec<RuleId>, id: RuleId, rules: &[Rule]) {
    let get = |id: RuleId| rules.get(id.0 as usize);
    let Some(rule) = get(id) else { return };
    let after = |other: &RuleId| {
        get(*other).is_some_and(|o| o.same_keys(rule) && more_general(&o.when, &rule.when))
    };
    let at = tried.iter().position(after).unwrap_or(tried.len());
    tried.insert(at, id);
}

/// `general` holds whenever `specific` does, and not the other way round. Of two
/// rules for the same keys the one with the more general conditions is tried
/// later; otherwise the order written is kept.
#[must_use]
pub fn more_general(general: &[Term], specific: &[Term]) -> bool {
    let within = |a: &[Term], b: &[Term]| a.iter().all(|t| b.iter().any(|u| t.alike(u)));
    within(general, specific) && !within(specific, general)
}
