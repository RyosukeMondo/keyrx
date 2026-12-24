//! A keymap as JSON, for a screen that edits it.
//!
//! Layers go by name here and times are milliseconds. A new kind of
//! [`Action`] or [`Term`] does not compile until it has a shape, and the screen
//! does not compile until that shape has a sentence.

use keyrx_engine::{Action, Block, Hold, Key, Keymap, LayerId, Micros, Rule, Term, Typing};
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
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct RuleShape {
    pub key: String,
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
    Layer { layer: String, on: bool },
    Ime { on: bool },
    Language { language: String, on: bool },
    Device { device: String },
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum ActionShape {
    Keys {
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
        tap: Option<String>,
        hold: HoldShape,
        after: u64,
        typing: TypingShape,
    },
    Once {
        modifier: String,
        within: u64,
    },
}

/// The value of `do` for every kind of action.
pub const KINDS: [&str; 6] = ["keys", "type", "layer", "toggle", "tap_hold", "once"];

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
    Ignored,
}

/// What the screen is shown of `keymap`.
pub fn from_keymap(keymap: &Keymap) -> KeymapShape {
    let block = |b: &Block| BlockShape {
        pattern: b.pattern.clone(),
        rules: b.rules().iter().map(|r| rule(keymap, r)).collect(),
    };
    KeymapShape {
        keyboards: keymap.blocks.iter().map(block).collect(),
    }
}

fn name(key: Key) -> String {
    key.name().unwrap_or("?").to_owned()
}

fn names(keys: &[Key]) -> Vec<String> {
    keys.iter().map(|&k| name(k)).collect()
}

fn rule(keymap: &Keymap, rule: &Rule) -> RuleShape {
    let layer = |id: LayerId| {
        let name = keymap.layers.get(usize::from(id.0));
        name.cloned().unwrap_or_else(|| "?".into())
    };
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
    };
    let action = match &rule.action {
        Action::Keys(keys) => ActionShape::Keys { keys: names(keys) },
        Action::Type(keys) => ActionShape::Type { keys: names(keys) },
        Action::Layer(id) => ActionShape::Layer { layer: layer(*id) },
        Action::Toggle(id) => ActionShape::Toggle { layer: layer(*id) },
        Action::TapHold {
            tap,
            hold,
            limit,
            typing,
        } => ActionShape::TapHold {
            tap: tap.map(name),
            hold: match hold {
                Hold::Key(key) => HoldShape::Key(name(*key)),
                Hold::Layer(id) => HoldShape::Layer(layer(*id)),
            },
            after: limit / 1000,
            typing: match typing {
                Typing::Decides => TypingShape::Decides,
                Typing::Ignored => TypingShape::Ignored,
            },
        },
        Action::Once { modifier, timeout } => ActionShape::Once {
            modifier: name(*modifier),
            within: timeout / 1000,
        },
    };
    RuleShape {
        key: name(rule.key),
        when: rule.when.iter().map(term).collect(),
        action,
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
    let mut maker = Maker {
        layers: Vec::new(),
        line: 0,
    };
    let blocks = shape.keyboards.iter().map(|b| {
        let rules = b.rules.iter().map(|r| maker.rule(r));
        Ok(Block::new(
            b.pattern.clone(),
            rules.collect::<Result<_, String>>()?,
        ))
    });
    let blocks = blocks.collect::<Result<_, String>>()?;
    Ok(Keymap {
        blocks,
        layers: maker.layers,
    })
}

struct Maker {
    layers: Vec<String>,
    line: u32,
}

fn key(name: &str) -> Result<Key, String> {
    Key::from_name(name).ok_or_else(|| format!("there is no key \"{name}\""))
}

fn keys(names: &[String]) -> Result<Vec<Key>, String> {
    names.iter().map(|n| key(n)).collect()
}

fn micros(ms: u64) -> Micros {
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

    fn term(&mut self, term: &TermShape) -> Term {
        match term {
            TermShape::Layer { layer, on } => Term::Layer(self.layer(layer), *on),
            TermShape::Ime { on } => Term::Ime(*on),
            TermShape::Language { language, on } => Term::Language(language.clone(), *on),
            TermShape::Device { device } => Term::Device(device.clone()),
        }
    }

    fn rule(&mut self, rule: &RuleShape) -> Result<Rule, String> {
        self.line += 1;
        Ok(Rule {
            key: key(&rule.key)?,
            when: rule.when.iter().map(|t| self.term(t)).collect(),
            action: self.action(&rule.action)?,
            line: self.line,
        })
    }

    fn action(&mut self, action: &ActionShape) -> Result<Action, String> {
        Ok(match action {
            ActionShape::Keys { keys: list } => Action::Keys(keys(list)?),
            ActionShape::Type { keys: list } => Action::Type(keys(list)?),
            ActionShape::Layer { layer } => Action::Layer(self.layer(layer)),
            ActionShape::Toggle { layer } => Action::Toggle(self.layer(layer)),
            ActionShape::TapHold {
                tap,
                hold,
                after,
                typing,
            } => Action::TapHold {
                tap: tap.as_deref().map(key).transpose()?,
                hold: match hold {
                    HoldShape::Key(name) => Hold::Key(key(name)?),
                    HoldShape::Layer(name) => Hold::Layer(self.layer(name)),
                },
                limit: micros(*after),
                typing: match typing {
                    TypingShape::Decides => Typing::Decides,
                    TypingShape::Ignored => Typing::Ignored,
                },
            },
            ActionShape::Once { modifier, within } => Action::Once {
                modifier: key(modifier)?,
                timeout: micros(*within),
            },
        })
    }
}
