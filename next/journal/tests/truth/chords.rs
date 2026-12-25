//! What the sentences about chords claim.

use keyrx_engine::Rule;

use crate::checks::{shown, Judge};
use crate::table::Said;
use crate::world::Press;

impl Judge<'_> {
    /// All keys of the chord went down in time, this one among them.
    pub(super) fn complete(&self, chord: &Rule) -> bool {
        let presses = || self.world.presses.iter();
        presses().any(|first| {
            first.down <= self.me().down
                && self.in_time_or_same(first, self.me())
                && chord.keys().all(|k| {
                    presses()
                        .any(|p| p.key == k && p.nth >= first.nth && self.in_time_or_same(first, p))
                })
        })
    }

    fn in_time_or_same(&self, first: &Press, other: &Press) -> bool {
        first.nth == other.nth || (first.nth < other.nth && self.in_time(first, other))
    }

    pub(super) fn chord(&self, said: &Said) -> bool {
        let me = self.me();
        let block = self.block();
        let within = said.get("within") == shown(block.chord_time());
        let of = |r: &&Rule, keys: &[&str]| {
            r.is_chord() && keys.iter().all(|n| r.keys().any(|k| k.name() == Some(n)))
        };
        let chord_with = |keys: &[&str], always: bool| {
            block
                .rules()
                .iter()
                .any(|r| of(&r, keys) && (!always || r.when.is_empty()))
        };
        match said.name {
            "gathers" => within && chord_with(&[me.name()], false),
            // Only with conditions can a chord stop to fit.
            "alone_unfit" => {
                let came = |p: &&Press| p.nth > me.nth && self.in_time(me, p);
                let came = self.world.presses.iter().filter(came);
                let all: Vec<_> = came.map(Press::name).chain([me.name()]).collect();
                let sure = |r: &Rule| r.when.is_empty() && of(&r, &all);
                chord_with(&[me.name()], false) && !block.rules().iter().any(sure)
            }
            // One of the keys is part of another chord on its own card.
            "alone_taken" => said.get("chords").split(", ").all(|chord| {
                let keys: Vec<_> = chord.split('+').collect();
                let came = |name: &&str| {
                    *name == me.name()
                        || self.other(name, |p| p.nth > me.nth && self.in_time(me, p))
                };
                let used = self.world.presses.iter().zip(self.all).any(|(p, told)| {
                    keys.contains(&p.name())
                        && p.nth > me.nth
                        && self.in_time(me, p)
                        && told.because.first().is_some_and(|s| s.name == "joins")
                });
                chord_with(&keys, false) && keys.iter().all(came) && used
            }),
            "alone_time" => {
                within
                    && said.get("chords").split(", ").all(|chord| {
                        let keys: Vec<_> = chord.split('+').collect();
                        let came = |name: &&str| {
                            *name == me.name()
                                || self.other(name, |p| p.nth > me.nth && self.in_time(me, p))
                        };
                        keys.contains(&me.name())
                            && chord_with(&keys, false)
                            && !keys.iter().all(came)
                    })
            }
            "alone_released" => {
                let end = me.down + block.chord_time();
                let up = |p: &Press| {
                    p.keyboard == me.keyboard && p.nth >= me.nth && p.up.is_some_and(|up| up < end)
                };
                (said.get("other") == me.name() && up(me)) || self.other(said.get("other"), up)
            }
            "alone_other" => {
                let with: Vec<_> = said.get("with").split('+').collect();
                let all = [&with[..], &[said.get("other")]].concat();
                let came = |name: &str| self.other(name, |p| p.nth > me.nth && self.in_time(me, p));
                with[0] == me.name() && all[1..].iter().all(|n| came(n)) && !chord_with(&all, true)
            }
            "alone_elsewhere" => self.other(said.get("other"), |p| {
                p.nth > me.nth && p.keyboard != me.keyboard && p.down - me.down < block.chord_time()
            }),
            "joins" => {
                let rule = self.world.rule(said.line());
                of(&rule, &[me.name(), said.get("first")])
                    && self.complete(rule)
                    && self.other(said.get("first"), |p| p.nth < me.nth && self.in_time(p, me))
            }
            "too_late" => within && self.too_late(said),
            _ => false,
        }
    }

    fn too_late(&self, said: &Said) -> bool {
        let me = self.me().nth;
        let presses = || self.world.presses.iter();
        let names = [said.get("first"), said.get("late")];
        let rule = self.world.rule(said.line());
        let sum = Self::adds_up(said.get("after"), said.get("within"), said.get("short"));
        let both = names
            .iter()
            .all(|n| rule.keys().any(|k| k.name() == Some(n)));
        sum && both
            && rule.is_chord()
            && presses().filter(|p| p.name() == names[0]).any(|first| {
                presses()
                    .filter(|p| {
                        p.name() == names[1] && p.keyboard == first.keyboard && p.nth > first.nth
                    })
                    .any(|late| {
                        let after = late.down - first.down;
                        [first.nth, late.nth].contains(&me)
                            && first.is_down(late.down)
                            && after >= self.block().chord_time()
                            && shown(after) == said.get("after")
                    })
            })
    }
}
