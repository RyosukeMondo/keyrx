//! The sentences about keys pressed together.

use keyrx_engine::{DeviceId, Key, Micros, NoChord, Rule};

use crate::follow::Still;
use crate::sentences::{less, ms};
use crate::words::{chord, key, keys, say, Language, Words};

fn list(chords: &[&Rule]) -> String {
    let chords = chords.iter().map(|r| chord(r));
    chords.collect::<Vec<_>>().join(", ")
}

impl Words<'_> {
    /// [`Words::waits`] for the first key of a possible chord.
    pub fn waits_for_chord(&self, behind: Key) -> String {
        say!(
            self,
            "Pressed, but waited: {} could still begin a chord.",
            "押されたが待った: {} がまだ同時押しの始まりかもしれない。",
            key(behind)
        )
    }

    pub fn gathers(&self, within: Micros) -> String {
        say!(
            self,
            "It can begin a chord, so it waits up to {} ms for the other keys.",
            "同時押しの始まりかもしれないので、ほかのキーを {} ミリ秒まで待つ。",
            ms(within)
        )
    }

    /// `with`: the first key and those that waited with it, of keyboard `on`;
    /// `chords`: what could still have come of it.
    pub fn alone(&self, why: NoChord, with: &[Key], chords: &[&Rule], on: DeviceId) -> String {
        match why {
            NoChord::TimeUp { .. } if chords.is_empty() => say!(
                self,
                "No chord: the conditions of the chord no longer hold.",
                "同時押しではない: 組の条件に合わなくなった。"
            ),
            NoChord::TimeUp { within } => say!(
                self,
                "No chord: not complete within {} ms: {}.",
                "同時押しではない: {} ミリ秒以内にそろわなかった組は {}。",
                ms(within),
                list(chords)
            ),
            NoChord::Released(other) => say!(
                self,
                "No chord: {} was released before it was complete.",
                "同時押しではない: そろう前に {} が離された。",
                key(other)
            ),
            NoChord::OtherKey { key: other, on: at } if at == on => say!(
                self,
                "No chord: {} was pressed, and no chord here has it together with {}.",
                "同時押しではない: {} が押されたが、ここには {} と一緒の組がない。",
                key(other),
                keys(with, "+")
            ),
            NoChord::OtherKey { key: other, .. } => say!(
                self,
                "No chord: {} was pressed on another keyboard, and a chord is made on one keyboard.",
                "同時押しではない: 別のキーボードの {} が押された。同時押しは1台のキーボードの中だけ。",
                key(other)
            ),
            NoChord::TooManyWaiting => say!(
                self,
                "No chord: too many keys were waiting.",
                "同時押しではない: 待っているキーが多すぎた。"
            ),
        }
    }

    /// All keys of `chords` came in time.
    pub fn taken(&self, chords: &[&Rule]) -> String {
        say!(
            self,
            "No chord: a key of each of these had gone to another chord: {}.",
            "同時押しではない: これらの組のキーは、先に別の同時押しに使われた: {}。",
            list(chords)
        )
    }

    pub fn too_late(
        &self,
        (late, first): (Key, Key),
        rule: &Rule,
        after: Micros,
        within: Micros,
    ) -> String {
        say!(
            self,
            "{} came {} ms after {}: {} ms too late for the chord {} (limit {} ms).",
            "{} は {} ミリ秒後（{} の後）に押されたので、{} ミリ秒遅れて同時押し {} になりませんでした（境目は {} ミリ秒）。",
            key(late),
            ms(after),
            key(first),
            less(after, within),
            self.line(rule),
            ms(within)
        )
    }

    pub fn joins(&self, rule: &Rule, first: Key) -> String {
        say!(
            self,
            "Part of a chord with {}, which did the work: {}.",
            "{} との同時押し。働いた規則: {}。",
            key(first),
            self.line(rule)
        )
    }

    pub fn still_counts(&self, other: Key, why: Still) -> String {
        match why {
            Still::WasDown => say!(
                self,
                "{} was released first, but still counts: it was down when this key was pressed.",
                "先に離された {} も、このキーを押した時に押されていたので有効です。",
                key(other)
            ),
            Still::ChordOf(first) => say!(
                self,
                "{} was released first, but still counts: its chord with {} began before this key.",
                "先に離された {} も、{} との同時押しがこのキーより前に始まったので有効です。",
                key(other),
                key(first)
            ),
        }
    }
}
