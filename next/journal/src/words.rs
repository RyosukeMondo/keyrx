//! The sentences of an explanation, in each language.

use keyrx_engine::{Action, Ended, Hold, Key, Keymap, LayerId, Micros, Outcome, Rule, Term, Why};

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

pub fn key(key: Key) -> String {
    match key.name() {
        Some(name) => name.to_owned(),
        None => "•".to_owned(),
    }
}

fn keys(list: &[Key], between: &str) -> String {
    let names: Vec<_> = list.iter().map(|&k| key(k)).collect();
    names.join(between)
}

fn ms(time: Micros) -> String {
    match time {
        0 => "0".into(),
        1..=9_999 => format!("{}.{}", time / 1000, time % 1000 / 100),
        _ => (time / 1000).to_string(),
    }
}

impl Words<'_> {
    fn layer(&self, id: LayerId) -> &str {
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
            Action::Type(list) => say!(self, "types {}", "{} と打つ", keys(list, " ")),
            Action::Layer(id) => self.while_layer(*id),
            Action::Toggle(id) => say!(
                self,
                "switches layer {}",
                "レイヤー {} の切り替え",
                self.layer(*id)
            ),
            Action::TapHold { tap, hold, .. } => {
                let tap = tap.map_or_else(|| say!(self, "nothing", "何もしない"), key);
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
        format!("{} → {action}{when}", key(rule.key))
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

    pub fn skipped(&self, rule: &Rule, term: usize) -> String {
        let but = rule.when.get(term).map(|t| self.term(t, false));
        let but = but.unwrap_or_default();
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
    fn line(&self, rule: &Rule) -> String {
        let text = self.rule(rule);
        match rule.line {
            0 => text,
            line => say!(self, "{} [line {}]", "{} [{}行目]", text, line),
        }
    }

    pub fn matched(&self, rule: &Rule) -> String {
        say!(self, "Used: {}", "使った規則: {}", self.line(rule))
    }

    pub fn unchanged(&self, skipped: Option<&str>) -> String {
        match skipped {
            None => say!(
                self,
                "No rule for this key on this keyboard, so it was sent as it is.",
                "このキーボードでは、このキーの規則はないので、そのまま送りました。"
            ),
            Some(why) => say!(self, "Sent as it is. {}.", "そのまま送りました。{}。", why),
        }
    }

    pub fn too_early(&self, first: Key) -> String {
        let first = key(first);
        say!(
            self,
            " {} was down when this key was pressed, but was released too soon to switch the layer on.",
            "押した時に {} も押されていましたが、早く離されたので、レイヤーは切り替わりませんでした。",
            first
        )
    }

    pub fn by_rule(&self, rule: &Rule) -> String {
        say!(
            self,
            "Did what the rule says: {}.",
            "規則どおり: {}。",
            self.line(rule)
        )
    }

    pub fn decided(&self, outcome: Outcome, why: Why, after: Micros, limit: Micros) -> String {
        // From the rounded numbers, so that the sentence adds up.
        let whole = |time: Micros| {
            if time < 10_000 {
                time
            } else {
                time / 1000 * 1000
            }
        };
        let (after_ms, limit_ms) = (ms(after), ms(limit));
        let short = ms(limit.saturating_sub(whole(after)));
        match (outcome, why) {
            (Outcome::Tap, _) => say!(
                self,
                "Tap: released after {} ms. {} ms more would have made it a hold (limit {} ms).",
                "軽く押した扱い: {} ミリ秒で離しました。あと {} ミリ秒長ければ「押し続けた」扱いでした（境目は {} ミリ秒）。",
                after_ms, short, limit_ms
            ),
            (Outcome::Nothing, _) => say!(
                self,
                "Nothing: released after {} ms, before the {} ms limit, and it has no tap key.",
                "何も送らず: {} ミリ秒で離しました。境目の {} ミリ秒より前で、軽く押した時のキーは決まっていません。",
                after_ms, limit_ms
            ),
            (Outcome::Hold, Why::OtherKeyTyped(other)) => say!(
                self,
                "Hold: {} was pressed and released while it was down, after {} ms (the {} ms limit did not matter).",
                "押し続けた扱い: 押している間に {} が押されて離されました（{} ミリ秒の時点。境目の {} ミリ秒は待っていません）。",
                key(other), after_ms, limit_ms
            ),
            (Outcome::Hold, Why::TooManyWaiting) => say!(
                self,
                "Hold: too many keys were waiting ({} ms, limit {} ms).",
                "押し続けた扱い: 待っているキーが多すぎました（{} ミリ秒、境目 {} ミリ秒）。",
                after_ms, limit_ms
            ),
            (Outcome::Hold, _) => say!(
                self,
                "Hold: it was still down at the {} ms limit.",
                "押し続けた扱い: 境目の {} ミリ秒を過ぎても押されていました。",
                limit_ms
            ),
        }
    }

    pub fn waits(&self, press: bool, behind: Key) -> String {
        let behind = key(behind);
        if press {
            say!(
                self,
                "Pressed, but waited: {} was not yet a tap or a hold.",
                "押されたが待った: {} がまだどちらか決まっていない。",
                behind
            )
        } else {
            say!(
                self,
                "Released, still waiting for {}.",
                "離された。まだ {} を待っている。",
                behind
            )
        }
    }

    pub fn resumes(&self) -> String {
        say!(self, "The wait is over.", "待ち終わり。")
    }

    pub fn taken_back(&self, modifier: Key) -> String {
        say!(
            self,
            "Pressed again: {} is no longer waiting for a key, and nothing else is sent.",
            "もう一度押されたので、待っていた {} を取り消しました。ほかには何も送りません。",
            key(modifier)
        )
    }

    pub fn hidden(&self) -> String {
        say!(
            self,
            "Hidden: the recording does not say which key this was, nor whether a rule applied.",
            "隠したキー: 記録には、どのキーか、規則が使われたかは残っていません。"
        )
    }

    pub fn unplugged(&self) -> String {
        say!(
            self,
            "Never decided: the keyboard was unplugged.",
            "決まらないまま、キーボードが外されました。"
        )
    }

    pub fn undecided(&self) -> String {
        say!(
            self,
            "Not decided yet: this key is still waiting.",
            "まだ決まっていません。待っています。"
        )
    }

    pub fn released(&self) -> String {
        say!(self, "Released.", "離された。")
    }

    pub fn repeat(&self) -> String {
        say!(
            self,
            "Repeated by the keyboard.",
            "キーボードの自動の繰り返し。"
        )
    }

    pub fn switched(&self, id: LayerId, on: bool) -> String {
        if on {
            say!(
                self,
                "Layer {} on.",
                "レイヤー {} がオンになった。",
                self.layer(id)
            )
        } else {
            say!(
                self,
                "Layer {} off.",
                "レイヤー {} がオフになった。",
                self.layer(id)
            )
        }
    }

    pub fn stays_on(&self, id: LayerId) -> String {
        say!(
            self,
            "Layer {} stays on: something else keeps it on.",
            "レイヤー {} はオンのまま。ほかの操作でもオンになっている。",
            self.layer(id)
        )
    }

    pub fn latched(&self, modifier: Key) -> String {
        say!(
            self,
            "{} stays down for the next key.",
            "{} を次のキーまで押したままにする。",
            key(modifier)
        )
    }

    pub fn unlatched(&self, modifier: Key, ended: Ended) -> String {
        let modifier = key(modifier);
        match ended {
            Ended::Used => say!(
                self,
                "{} was for one key only and ends.",
                "1キー分の {} が終わり。",
                modifier
            ),
            Ended::TimeUp => say!(
                self,
                "{} ends: its time ran out.",
                "時間が来たので、{} は終わり。",
                modifier
            ),
            Ended::Cancelled => say!(self, "{} is taken back.", "{} を取り消した。", modifier),
        }
    }

    pub fn sent(&self, k: Key, press: bool) -> String {
        if press {
            say!(self, "Sent: {} down.", "送った: {} を押す。", key(k))
        } else {
            say!(self, "Sent: {} up.", "送った: {} を離す。", key(k))
        }
    }

    pub fn shared(&self, k: Key, press: bool) -> String {
        if press {
            say!(
                self,
                "{} is already down; nothing sent.",
                "{} はもう押されているので送らない。",
                key(k)
            )
        } else {
            say!(
                self,
                "Something else still holds {}; nothing sent.",
                "{} はほかの操作でも押されているので離さない。",
                key(k)
            )
        }
    }
}
