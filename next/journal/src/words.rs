//! How keys, rules and conditions are called, in each language.

use keyrx_engine::{Action, Hold, Key, Keymap, LayerId, Rule, Skipped, Term};

/// The language explanations are written in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Language {
    #[default]
    English,
    Japanese,
}

/// Writes about one keymap in one language.
#[derive(Clone, Copy)]
pub struct Words<'k> {
    pub keymap: &'k Keymap,
    pub language: Language,
}

/// Picks the text for the language.
macro_rules! say {
    ($words:expr, $en:literal, $ja:literal $(, $($args:tt)*)?) => {
        match $words.language {
            Language::English => format!($en $(, $($args)*)?),
            Language::Japanese => format!($ja $(, $($args)*)?),
        }
    };
}

pub(crate) use say;

pub fn key(key: Key) -> String {
    match key.name() {
        Some(name) => name.to_owned(),
        None => "•".to_owned(),
    }
}

pub fn keys(list: &[Key], between: &str) -> String {
    let names: Vec<_> = list.iter().map(|&k| key(k)).collect();
    names.join(between)
}

/// `Space`, or `J+K` for a chord.
pub fn chord(rule: &Rule) -> String {
    keys(&rule.keys().collect::<Vec<_>>(), "+")
}

impl Words<'_> {
    pub fn layer(&self, id: LayerId) -> &str {
        let name = self.keymap.layers.get(usize::from(id.0));
        name.map_or("?", String::as_str)
    }

    fn hold(&self, hold: Hold) -> String {
        match hold {
            Hold::Key(k) => key(k),
            Hold::Layer(id) => self.while_layer(id),
        }
    }

    fn while_layer(&self, id: LayerId) -> String {
        say!(self, "layer {}", "レイヤー {}", self.layer(id))
    }

    /// `H → Left (layer nav)`
    pub fn rule(&self, rule: &Rule) -> String {
        let action = match &rule.action {
            Action::Keys(list) => keys(list, "+"),
            Action::Unshifted(list) => {
                say!(self, "{} without Shift", "Shift なしの {}", keys(list, "+"))
            }
            Action::Type(list) => say!(self, "types {}", "{} と打つ", keys(list, " ")),
            Action::Layer(id) => self.while_layer(*id),
            Action::Toggle(id) => say!(
                self,
                "switches layer {}",
                "レイヤー {} の切り替え",
                self.layer(*id)
            ),
            Action::TapHold { tap, hold, .. } => {
                let tap = if tap.is_empty() {
                    say!(self, "nothing", "何もしない")
                } else {
                    keys(tap, "+")
                };
                let hold = self.hold(*hold);
                say!(
                    self,
                    "tap {}, hold {}",
                    "軽く押すと {}、押し続けると {}",
                    tap,
                    hold
                )
            }
            Action::Once { modifier, .. } => {
                say!(
                    self,
                    "{} for the next key, or for as long as it is held",
                    "次の1キーだけ {}（押し続ければその間ずっと）",
                    key(*modifier)
                )
            }
        };
        let when: Vec<_> = rule.when.iter().map(|t| self.term(t, true)).collect();
        let when = if when.is_empty() {
            String::new()
        } else {
            format!(" ({})", when.join(", "))
        };
        format!("{} → {action}{when}", chord(rule))
    }

    /// The condition as it is written (`holds`) or as it was instead.
    fn term(&self, term: &Term, holds: bool) -> String {
        let on = |on: bool| match self.language {
            Language::English => {
                if on {
                    "on"
                } else {
                    "off"
                }
            }
            Language::Japanese => {
                if on {
                    "オン"
                } else {
                    "オフ"
                }
            }
        };
        match term {
            Term::Layer(id, is) => {
                say!(
                    self,
                    "layer {} {}",
                    "レイヤー {} が{}",
                    self.layer(*id),
                    on(*is == holds)
                )
            }
            Term::Ime(is) => say!(self, "input method {}", "日本語入力が{}", on(*is == holds)),
            Term::Language(tag, is) if *is == holds => {
                say!(self, "language {}", "入力の言語が {}", tag)
            }
            Term::Language(tag, _) => say!(self, "language not {}", "入力の言語が {} 以外", tag),
            Term::App(names, is) if *is == holds => {
                let names = self.one_of(names);
                say!(self, "application {}", "前面のアプリが{}", names)
            }
            Term::App(names, _) => {
                let names = self.one_of(names);
                say!(self, "application not {}", "前面のアプリが{}以外", names)
            }
            Term::Held(modifier, is) => match (self.language, *is == holds) {
                (Language::English, true) => format!("{} held", modifier.name()),
                (Language::English, false) => format!("{} not held", modifier.name()),
                (Language::Japanese, true) => format!("{} を押している", modifier.name()),
                (Language::Japanese, false) => format!("{} を押していない", modifier.name()),
            },
            Term::Device(pattern) if holds => {
                say!(self, "keyboard \"{}\"", "キーボードが「{}」", pattern)
            }
            Term::Device(pattern) => {
                say!(
                    self,
                    "keyboard not \"{}\"",
                    "キーボードが「{}」以外",
                    pattern
                )
            }
        }
    }

    /// `"a" or "b"`
    fn one_of(&self, names: &[String]) -> String {
        let (quoted, or): (Vec<_>, _) = match self.language {
            Language::English => (names.iter().map(|n| format!("\"{n}\"")).collect(), " or "),
            Language::Japanese => (names.iter().map(|n| format!("「{n}」")).collect(), "か"),
        };
        quoted.join(or)
    }

    pub fn skipped(&self, rule: &Rule, skipped: Skipped) -> String {
        let but = match rule.when.get(usize::from(skipped.term)) {
            Some(_) if skipped.unknown => say!(self, "application not known", "前面のアプリが不明"),
            Some(term) => self.term(term, false),
            None => String::new(),
        };
        let rule = self.line(rule);
        say!(
            self,
            "Not used: {} — {}",
            "使わなかった規則: {} — {}だったため",
            rule,
            but
        )
    }

    /// The rule with its line, if known.
    pub fn line(&self, rule: &Rule) -> String {
        let text = self.rule(rule);
        match rule.line {
            0 => text,
            line => say!(self, "{} [line {}]", "{} [{}行目]", text, line),
        }
    }

    pub fn matched(&self, rule: &Rule) -> String {
        say!(self, "Used: {}", "使った規則: {}", self.line(rule))
    }
}
