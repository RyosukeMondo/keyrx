//! The sentences of an explanation, in each language.

use keyrx_engine::{Ended, Key, LayerId, Micros, Ordinary, Outcome, Rule, Why, NEVER};

use crate::words::{key, say, Language, Words};

pub fn ms(time: Micros) -> String {
    match time {
        0 => "0".into(),
        1..=9_999 => format!("{}.{}", time / 1000, time % 1000 / 100),
        _ => (time / 1000).to_string(),
    }
}

/// What is left of `more` after `less`, from the numbers as they are written, so
/// that the sentence adds up.
pub fn less(more: Micros, less: Micros) -> String {
    let written = |time: Micros| match time {
        0..=9_999 => time / 100 * 100,
        _ => time / 1000 * 1000,
    };
    ms(written(more).saturating_sub(written(less)))
}

impl Words<'_> {
    /// `chord`: the key is part of one.
    pub fn no_rule(&self, chord: bool) -> String {
        if chord {
            say!(
                self,
                "No rule for this key alone on this keyboard, so it was sent as it is.",
                "このキーボードでは、このキーだけの規則はないので、そのまま送りました。"
            )
        } else {
            say!(
                self,
                "No rule for this key on this keyboard, so it was sent as it is.",
                "このキーボードでは、このキーの規則はないので、そのまま送りました。"
            )
        }
    }

    pub fn unchanged(&self, skipped: &str) -> String {
        say!(
            self,
            "Sent as it is. {}.",
            "そのまま送りました。{}。",
            skipped
        )
    }

    /// `first` would have switched the layer on, but became a tap.
    pub fn was_tap(&self, first: Key, why: Why) -> String {
        let first = key(first);
        match why {
            Why::SameHand(other) => say!(
                self,
                " {} was down when this key was pressed, but {} of the same hand made it a tap, so it did not switch the layer on.",
                "押した時に {} も押されていましたが、同じ手の {} が打たれて軽く押した扱いになったので、レイヤーは切り替わりませんでした。",
                first,
                key(other)
            ),
            Why::JustTyped { .. } => say!(
                self,
                " {} was down when this key was pressed, but was a tap because a key was typed just before it, so it did not switch the layer on.",
                "押した時に {} も押されていましたが、その直前に別のキーが打たれて軽く押した扱いになったので、レイヤーは切り替わりませんでした。",
                first
            ),
            _ => say!(
                self,
                " {} was down when this key was pressed, but was released too soon to switch the layer on.",
                "押した時に {} も押されていましたが、早く離されたので、レイヤーは切り替わりませんでした。",
                first
            ),
        }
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
        let (after_ms, limit_ms) = (ms(after), ms(limit));
        let short = less(limit, after);
        match (outcome, why) {
            (Outcome::Tap, Why::SameHand(other)) => say!(
                self,
                "Tap: {} of the same hand was typed {} ms after it, which makes it a tap.",
                "軽く押した扱い: 同じ手の {} が打たれたからです（{} ミリ秒後）。",
                key(other), after_ms
            ),
            (Outcome::Nothing, Why::SameHand(other)) => say!(
                self,
                "Nothing: {} of the same hand was typed {} ms after it, so it is no hold, and it has no tap key.",
                "何も送らず: 同じ手の {} が打たれたので（{} ミリ秒後）、押し続けた扱いではありません。軽く押した時のキーは決まっていません。",
                key(other), after_ms
            ),
            (Outcome::Tap, Why::JustTyped { ago, pause }) => say!(
                self,
                "Tap at once: a key was typed only {} ms before (a hold needs a pause of {} ms).",
                "すぐに軽く押した扱い: {} ミリ秒前に別のキーを打ったばかりでした（押し続けた扱いには {} ミリ秒の間が必要です）。",
                ms(ago), ms(pause)
            ),
            (Outcome::Nothing, Why::JustTyped { ago, pause }) => say!(
                self,
                "Nothing: a key was typed only {} ms before (a hold needs a pause of {} ms), and it has no tap key.",
                "何も送らず: {} ミリ秒前に別のキーを打ったばかりで（押し続けた扱いには {} ミリ秒の間が必要です）、軽く押した時のキーは決まっていません。",
                ms(ago), ms(pause)
            ),
            (Outcome::Tap, _) if limit == NEVER => say!(
                self,
                "Tap: released after {} ms, and no other key was pressed meanwhile.",
                "軽く押した扱い: {} ミリ秒で離すまで、ほかのキーは押されませんでした。",
                after_ms
            ),
            (Outcome::Nothing, _) if limit == NEVER => say!(
                self,
                "Nothing: released after {} ms, no other key was pressed meanwhile, and it has no tap key.",
                "何も送らず: {} ミリ秒で離すまで、ほかのキーは押されませんでした。軽く押した時のキーは決まっていません。",
                after_ms
            ),
            (Outcome::Hold, Why::OtherKeyPressed(other)) => say!(
                self,
                "Hold: {} was pressed while it was down, after {} ms, which decides at once.",
                "押し続けた扱い: 押している間に {} が押されたからです（{} ミリ秒の時点。すぐに決まります）。",
                key(other), after_ms
            ),
            (Outcome::Hold, Why::OtherKeyRolled(other)) => say!(
                self,
                "Hold: {}, pressed before it, was released first and is the one tapped.",
                "押し続けた扱い: 先に押された {} が先に離され、そちらが軽く押した扱いになりました。",
                key(other)
            ),
            (Outcome::Hold, Why::OtherKeyTyped(other)) if limit == NEVER => say!(
                self,
                "Hold: {} was pressed and released while it was down, after {} ms.",
                "押し続けた扱い: 押している間に {} が押されて離されました（{} ミリ秒の時点）。",
                key(other), after_ms
            ),
            (Outcome::Hold, Why::TooManyWaiting) if limit == NEVER => say!(
                self,
                "Hold: too many keys were waiting ({} ms).",
                "押し続けた扱い: 待っているキーが多すぎました（{} ミリ秒）。",
                after_ms
            ),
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
                "押し続けた扱い: 境目の {} ミリ秒の時点で、まだ押されていました。",
                limit_ms
            ),
        }
    }

    pub fn rolled(&self, over: Key) -> String {
        say!(
            self,
            "Tap after all: released before {}, which was pressed after it.",
            "軽く押した扱いに変更: 後から押された {} より先に離されました。",
            key(over)
        )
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

    /// [`Words::waits`] for a key of another keyboard.
    pub fn waits_for_other(&self, behind: Key) -> String {
        say!(
            self,
            "Pressed, but waited: {} on another keyboard was not yet a tap or a hold, and it could change this key.",
            "押されたが待った: 別のキーボードの {} がまだどちらか決まっていない。このキーの働きも変わりうる。",
            key(behind)
        )
    }

    pub fn release_waits(&self, behind: Key) -> String {
        say!(
            self,
            "Released, but {} was pressed before that and is not decided, so what this key does ends after it.",
            "離された。ただし {} はその前に押されていてまだ決まっていないので、このキーの働きはその後で終わる。",
            key(behind)
        )
    }

    pub fn resumes(&self) -> String {
        say!(self, "The wait is over.", "待ち終わり。")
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

    pub fn not_latched(&self, modifier: Key, why: Ordinary) -> String {
        let modifier = key(modifier);
        match why {
            Ordinary::Used => say!(
                self,
                "Another key was typed while it was down, so {} ends here and does not wait for the next key.",
                "押している間に別のキーが打たれたので、{} はここで終わり。次のキーは待たない。",
                modifier
            ),
            Ordinary::UsedElsewhere => say!(
                self,
                "A key was typed on another keyboard while it was down, so {} ends here and does not wait for the next key.",
                "押している間に別のキーボードで打たれたので、{} はここで終わり。次のキーは待たない。",
                modifier
            ),
            Ordinary::Held { after, limit } => say!(
                self,
                "Held for {} ms, so this was an ordinary {}: it does not wait for the next key (a tap is shorter than {} ms).",
                "{} ミリ秒押し続けたので、ふつうの {} として働きました。次のキーは待ちません（軽く押した扱いは {} ミリ秒より短い時）。",
                ms(after),
                modifier,
                ms(limit)
            ),
            Ordinary::PressedAgain => say!(
                self,
                "Pressed again: {} was waiting for a key and no longer does.",
                "もう一度押されたので、次のキーを待っていた {} を取り消しました。",
                modifier
            ),
        }
    }

    pub fn outlasts(&self, modifier: Key, behind: Key) -> String {
        say!(
            self,
            "The time of {} is over, but {} was pressed in time and is not decided, so it stays until then.",
            "{} の時間は過ぎたが、間に合って押された {} がまだ決まっていないので、それまで残す。",
            key(modifier),
            key(behind)
        )
    }

    pub fn in_time_for(&self, modifier: Key) -> String {
        say!(
            self,
            "{} was waiting for a key, and this one was pressed in time.",
            "次のキーを待っていた {} に、このキーは間に合った。",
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
            Ended::PressedAgain => say!(
                self,
                "{} no longer waits for a key: its key was pressed again.",
                "同じキーがもう一度押されたので、{} は次のキーを待つのをやめた。",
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

    pub fn again(&self, k: Key) -> String {
        say!(
            self,
            "Something else holds {}, so it goes up and down again to be typed.",
            "{} はほかの操作で押されたままなので、一度離して押し直す。",
            key(k)
        )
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
