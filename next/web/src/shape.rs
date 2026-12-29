//! A keymap as JSON, for a screen that edits it.
//!
//! Layers go by name here and times are milliseconds. A new kind of
//! [`Action`] or [`Term`] does not compile until it has a shape, and the screen
//! does not compile until that shape has a sentence.

use keyrx_engine::{
    Action, Block, Hand, Hold, Key, Keymap, LayerId, Micros, Modifier, Rule, Term, Typing, NEVER,
    USUAL_CHORD_TIME, USUAL_LIMIT,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct KeymapShape {
    pub keyboards: Vec<BlockShape>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct BlockShape {
    #[serde(rename = "match")]
    pub pattern: String,
    pub rules: Vec<RuleShape>,
    /// The keys of a chord are pressed within this time.
    #[serde(default = "usual_chord_time")]
    pub chord_within: u64,
    /// Each key has only its own modifiers and those the user holds.
    #[serde(default)]
    pub exact_modifiers: bool,
    /// Keys that are not typed with the usual hand.
    #[serde(default)]
    pub hands: Vec<HandShape>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct HandShape {
    pub key: String,
    pub hand: SideShape,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideShape {
    Left,
    Right,
    Either,
}

fn usual_chord_time() -> u64 {
    USUAL_CHORD_TIME / 1000
}

fn usual_limit() -> u64 {
    USUAL_LIMIT / 1000
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct RuleShape {
    pub key: String,
    /// The other keys of a chord.
    #[serde(default)]
    pub with: Vec<String>,
    #[serde(default)]
    pub when: Vec<TermShape>,
    pub action: ActionShape,
    /// Line in the file it was read from, 0 if it was made on the screen.
    #[serde(default)]
    pub line: u32,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum TermShape {
    Layer {
        layer: String,
        on: bool,
    },
    Ime {
        on: bool,
    },
    Language {
        language: String,
        on: bool,
    },
    Device {
        device: String,
    },
    App {
        apps: Vec<String>,
        on: bool,
    },
    /// `Shift`, `Ctrl`, `Alt` or `Meta`, held by the user.
    Held {
        modifier: String,
        on: bool,
    },
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum ActionShape {
    Keys {
        keys: Vec<String>,
    },
    /// The same with every Shift up that is held.
    Unshifted {
        keys: Vec<String>,
    },
    Type {
        keys: Vec<String>,
    },
    Layer {
        layer: String,
    },
    Toggle {
        layer: String,
    },
    TapHold {
        /// Typed together; empty: nothing.
        tap: Vec<String>,
        hold: HoldShape,
        /// `None`: no time makes it a hold.
        after: Option<u64>,
        typing: TypingShape,
        /// No hold this soon after typing, 0 = never mind.
        #[serde(default)]
        pause: u64,
    },
    Once {
        modifier: String,
        within: u64,
        /// Held this long, it is an ordinary modifier.
        #[serde(default = "usual_limit")]
        after: u64,
    },
}

/// The value of `do` for every kind of action.
pub const KINDS: [&str; 7] = [
    "keys",
    "unshifted",
    "type",
    "layer",
    "toggle",
    "tap_hold",
    "once",
];

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldShape {
    Key(String),
    Layer(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypingShape {
    Decides,
    AtOnce,
    Ignored,
    OtherHand,
}

/// What the screen is shown of `keymap`.
pub fn from_keymap(keymap: &Keymap) -> KeymapShape {
    let block = |b: &Block| BlockShape {
        pattern: b.pattern.clone(),
        rules: b.rules().iter().map(|r| rule(keymap, r)).collect(),
        chord_within: b.chord_time() / 1000,
        exact_modifiers: b.exact_modifiers(),
        hands: b.hands().iter().map(hand).collect(),
    };
    KeymapShape {
        keyboards: keymap.blocks.iter().map(block).collect(),
    }
}

pub fn name(key: Key) -> String {
    key.name().unwrap_or("?").to_owned()
}

fn hand((key, hand): &(Key, Hand)) -> HandShape {
    HandShape {
        key: name(*key),
        hand: side_of(*hand),
    }
}

pub fn side_of(hand: Hand) -> SideShape {
    match hand {
        Hand::Left => SideShape::Left,
        Hand::Right => SideShape::Right,
        Hand::Either => SideShape::Either,
    }
}

pub fn names(keys: &[Key]) -> Vec<String> {
    keys.iter().map(|&k| name(k)).collect()
}

fn layer(layers: &[String], id: LayerId) -> String {
    let name = layers.get(usize::from(id.0));
    name.cloned().unwrap_or_else(|| "?".into())
}

/// Conditions, with the layers of this table.
pub fn terms(layers: &[String], terms: &[Term]) -> Vec<TermShape> {
    let layer = |id: LayerId| layer(layers, id);
    let term = |term: &Term| match term {
        Term::Layer(id, on) => TermShape::Layer {
            layer: layer(*id),
            on: *on,
        },
        Term::Ime(on) => TermShape::Ime { on: *on },
        Term::Language(tag, on) => TermShape::Language {
            language: tag.clone(),
            on: *on,
        },
        Term::Device(pattern) => TermShape::Device {
            device: pattern.clone(),
        },
        Term::App(patterns, on) => TermShape::App {
            apps: patterns.clone(),
            on: *on,
        },
        Term::Held(modifier, on) => TermShape::Held {
            modifier: modifier.name().to_owned(),
            on: *on,
        },
    };
    terms.iter().map(term).collect()
}

/// What a rule does, with the layers of this table.
pub fn action(layers: &[String], action: &Action) -> ActionShape {
    let layer = |id: LayerId| layer(layers, id);
    match action {
        Action::Keys(keys) => ActionShape::Keys { keys: names(keys) },
        Action::Unshifted(keys) => ActionShape::Unshifted { keys: names(keys) },
        Action::Type(keys) => ActionShape::Type { keys: names(keys) },
        Action::Layer(id) => ActionShape::Layer { layer: layer(*id) },
        Action::Toggle(id) => ActionShape::Toggle { layer: layer(*id) },
        Action::TapHold {
            tap,
            hold,
            limit,
            typing,
            pause,
        } => ActionShape::TapHold {
            tap: names(tap),
            hold: match hold {
                Hold::Key(key) => HoldShape::Key(name(*key)),
                Hold::Layer(id) => HoldShape::Layer(layer(*id)),
            },
            after: (*limit != NEVER).then_some(limit / 1000),
            typing: match typing {
                Typing::Decides => TypingShape::Decides,
                Typing::AtOnce => TypingShape::AtOnce,
                Typing::Ignored => TypingShape::Ignored,
                Typing::OtherHand => TypingShape::OtherHand,
            },
            pause: pause / 1000,
        },
        Action::Once {
            modifier,
            timeout,
            limit,
        } => ActionShape::Once {
            modifier: name(*modifier),
            within: timeout / 1000,
            after: limit / 1000,
        },
    }
}

fn rule(keymap: &Keymap, rule: &Rule) -> RuleShape {
    RuleShape {
        key: name(rule.key),
        with: names(&rule.with),
        when: terms(&keymap.layers, &rule.when),
        action: action(&keymap.layers, &rule.action),
        line: rule.line,
    }
}

/// The keymap a screen asks for. Its rules get the numbers 1, 2, 3... as their
/// lines, over all keyboards, so that an explanation names a rule and not a
/// place in some text.
///
/// # Errors
///
/// When there is no key with a name that is used.
pub fn to_keymap(shape: &KeymapShape) -> Result<Keymap, String> {
    let mut maker = Maker::default();
    let blocks = shape.keyboards.iter().map(|b| {
        let rules = b.rules.iter().map(|r| maker.rule(r));
        let hands = b.hands.iter().map(|h| Ok((key(&h.key)?, side(h.hand))));
        let rules = rules.collect::<Result<_, String>>()?;
        Ok(Block::new(b.pattern.clone(), rules)
            .with_chord_time(micros(b.chord_within))
            .with_exact_modifiers(b.exact_modifiers)
            .with_hands(hands.collect::<Result<_, String>>()?))
    });
    let blocks = blocks.collect::<Result<_, String>>()?;
    Ok(Keymap {
        blocks,
        layers: maker.layers,
    })
}

/// Turns shapes into what the engine reads, and collects the layers.
#[derive(Default)]
pub struct Maker {
    pub layers: Vec<String>,
    line: u32,
}

pub(crate) fn key(name: &str) -> Result<Key, String> {
    Key::from_name(name).ok_or_else(|| format!("there is no key \"{name}\""))
}

pub(crate) fn keys(names: &[String]) -> Result<Vec<Key>, String> {
    names.iter().map(|n| key(n)).collect()
}

pub fn side(hand: SideShape) -> Hand {
    match hand {
        SideShape::Left => Hand::Left,
        SideShape::Right => Hand::Right,
        SideShape::Either => Hand::Either,
    }
}

pub fn micros(ms: u64) -> Micros {
    ms.saturating_mul(1000)
}

impl Maker {
    fn layer(&mut self, name: &str) -> LayerId {
        let at = self.layers.iter().position(|l| l == name);
        let at = at.unwrap_or_else(|| {
            self.layers.push(name.to_owned());
            self.layers.len() - 1
        });
        LayerId(u16::try_from(at).unwrap_or(u16::MAX))
    }

    /// # Errors
    ///
    /// A modifier that there is not.
    pub fn term(&mut self, term: &TermShape) -> Result<Term, String> {
        Ok(match term {
            TermShape::Layer { layer, on } => Term::Layer(self.layer(layer), *on),
            TermShape::Ime { on } => Term::Ime(*on),
            TermShape::Language { language, on } => Term::Language(language.clone(), *on),
            TermShape::Device { device } => Term::Device(device.clone()),
            TermShape::App { apps, on } => Term::App(apps.clone(), *on),
            TermShape::Held { modifier, on } => {
                let known = Modifier::NAMES.iter().find(|(_, name)| name == modifier);
                let known = known.ok_or_else(|| format!("there is no modifier \"{modifier}\""))?;
                Term::Held(known.0, *on)
            }
        })
    }

    fn rule(&mut self, rule: &RuleShape) -> Result<Rule, String> {
        self.line += 1;
        Ok(Rule {
            key: key(&rule.key)?,
            with: keys(&rule.with)?,
            when: (rule.when.iter().map(|t| self.term(t))).collect::<Result<_, _>>()?,
            action: self.action(&rule.action)?,
            line: self.line,
        })
    }

    pub(crate) fn action(&mut self, action: &ActionShape) -> Result<Action, String> {
        Ok(match action {
            ActionShape::Keys { keys: list } => Action::Keys(keys(list)?),
            ActionShape::Unshifted { keys: list } => Action::Unshifted(keys(list)?),
            ActionShape::Type { keys: list } => Action::Type(keys(list)?),
            ActionShape::Layer { layer } => Action::Layer(self.layer(layer)),
            ActionShape::Toggle { layer } => Action::Toggle(self.layer(layer)),
            ActionShape::TapHold {
                tap,
                hold,
                after,
                typing,
                pause,
            } => Action::TapHold {
                tap: keys(tap)?,
                hold: match hold {
                    HoldShape::Key(name) => Hold::Key(key(name)?),
                    HoldShape::Layer(name) => Hold::Layer(self.layer(name)),
                },
                limit: after.map_or(NEVER, micros),
                typing: match typing {
                    TypingShape::Decides => Typing::Decides,
                    TypingShape::AtOnce => Typing::AtOnce,
                    TypingShape::Ignored => Typing::Ignored,
                    TypingShape::OtherHand => Typing::OtherHand,
                },
                pause: micros(*pause),
            },
            ActionShape::Once {
                modifier,
                within,
                after,
            } => Action::Once {
                modifier: key(modifier)?,
                timeout: micros(*within),
                limit: micros(*after),
            },
        })
    }
}
