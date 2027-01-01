//! What each sentence claims.

use keyrx_engine::{Action, Hold, Rule, Typing, NEVER};
use keyrx_journal::{Card, Kind};
use proptest::prelude::*;

use crate::table::Said;
use crate::world::{Press, World};
use crate::Told;

/// A time as it is written.
pub fn shown(micros: u64) -> String {
    match micros {
        0 => "0".into(),
        1..=9_999 => format!("{}.{}", micros / 1000, micros / 100 % 10),
        _ => (micros / 1000).to_string(),
    }
}

/// A key that is no modifier went down, or was down already.
fn types(step: &Said) -> bool {
    let key = keyrx_engine::Key::from_name(step.get("key"));
    ["sent_down", "shared_down"].contains(&step.name) && key.is_some_and(|k| !k.is_modifier())
}

/// Checks what is said about the press with the number `at`.
pub struct Judge<'a> {
    pub world: &'a World<'a>,
    pub all: &'a [Told],
    pub cards: &'a [Card],
    pub at: usize,
}

impl Judge<'_> {
    pub fn me(&self) -> &Press {
        &self.world.presses[self.at]
    }

    /// Another press of a key with this name for which `is` holds.
    pub fn other(&self, name: &str, is: impl Fn(&Press) -> bool) -> bool {
        let me = self.me().nth;
        let all = self.world.presses.iter().chain(&self.world.before);
        all.filter(|p| p.name() == name && p.nth != me).any(is)
    }

    pub fn block(&self) -> &keyrx_engine::Block {
        &self.world.keymap.blocks[0]
    }

    /// The tap-hold rules of this key.
    fn tap_holds(&self) -> impl Iterator<Item = &Action> {
        let mine = |r: &&Rule| r.key == self.me().key && !r.is_chord();
        let all = self.block().rules().iter().filter(mine).map(|r| &r.action);
        all.filter(|a| matches!(a, Action::TapHold { .. }))
    }

    /// One of its tap-hold rules has this limit, and a tap key or none.
    fn limited(&self, said: &Said, taps: Option<bool>) -> bool {
        self.tap_holds().any(|a| {
            matches!(a, Action::TapHold { limit, tap, .. }
            if shown(*limit) == said.get("limit") && taps.is_none_or(|t| t != tap.is_empty()))
        })
    }

    /// One of its tap-hold rules has no limit, and a tap key or none.
    fn unlimited(&self, taps: Option<bool>) -> bool {
        self.tap_holds().any(|a| {
            matches!(a, Action::TapHold { limit: NEVER, tap, .. }
            if taps.is_none_or(|t| t != tap.is_empty()))
        })
    }

    /// Three numbers of one sentence add up.
    pub fn adds_up(more: &str, less: &str, rest: &str) -> bool {
        let number = |text: &str| text.parse::<f64>().unwrap();
        let missing = number(more) - number(less) - number(rest);
        // From 10 ms on, parts of milliseconds are not written.
        missing > -0.001 && missing < if number(rest) < 10.0 { 0.001 } else { 1.0 }
    }

    /// Both are keys of one hand by the rules.
    fn same_hand(&self, other: &Press) -> bool {
        let block = self.block();
        block.hand(self.me().key).same(block.hand(other.key))
    }

    pub fn in_time(&self, first: &Press, other: &Press) -> bool {
        first.keyboard == other.keyboard && other.down - first.down < self.block().chord_time()
    }

    /// Whether `said` is true; `when` for a step.
    pub fn holds(&self, when: Option<u64>, said: &Said) -> bool {
        let me = self.me();
        let known = when.is_none_or(|at| at >= me.down);
        known
            && match said.name {
                "no_rule" | "no_rule_alone" | "unchanged" | "skipped" | "was_tap_hand"
                | "was_tap_early" | "was_tap_soon" | "by_rule" | "matched" => {
                    self.rules(when, said)
                }
                "tap" | "tap_hand" | "tap_soon" | "nothing" | "nothing_hand" | "nothing_soon"
                | "hold" | "hold_other" | "hold_many" | "tap_never" | "nothing_never"
                | "rolled" | "hold_rolled" | "hold_pressed" | "hold_other_never"
                | "hold_many_never" => self.decided(said),
                "waits" | "waits_other" | "waits_chord" | "up_waits" | "release_waits"
                | "still" | "still_chord" | "resumes" | "released" | "repeat" => {
                    self.waits(when.unwrap_or(u64::MAX), said)
                }
                "gathers" | "alone_time" | "alone_released" | "alone_elsewhere" | "alone_other"
                | "alone_many" | "alone_taken" | "alone_unfit" | "joins" | "too_late" => {
                    self.chord(said)
                }
                "undecided" => self.cards[self.at].kind == Kind::Undecided && !self.gone(),
                "unplugged" => self.cards[self.at].kind == Kind::Undecided && self.gone(),
                _ => self.sent(when, said),
            }
    }

    fn gone(&self) -> bool {
        self.world
            .unplugged
            .iter()
            .any(|u| u.1 == self.me().keyboard)
    }

    fn rules(&self, when: Option<u64>, said: &Said) -> bool {
        let me = self.me();
        let own = |r: &Rule| r.key == me.key && !r.is_chord();
        let in_chord = |r: &Rule| r.is_chord() && r.keys().any(|k| k == me.key);
        match said.name {
            "no_rule" => !self.block().rules().iter().any(|r| own(r) || in_chord(r)),
            "no_rule_alone" => {
                let rules = self.block().rules();
                !rules.iter().any(own) && rules.iter().any(in_chord)
            }
            "unchanged" | "skipped" => {
                let rule = self.world.rule(said.line());
                own(rule)
                    && self
                        .world
                        .condition_failed(rule, said.get("but"), when, me.keyboard)
            }
            "by_rule" | "matched" => {
                let rule = self.world.rule(said.line());
                own(rule) || (in_chord(rule) && self.complete(rule))
            }
            _ => self.was_tap(said),
        }
    }

    /// The key that is blamed was down, would have switched the layer on that
    /// the rule asks for, and its own card says the same.
    fn was_tap(&self, said: &Said) -> bool {
        let me = self.me();
        let mine = &self.all[self.at].because[0];
        let needs = mine.get("but").strip_prefix("layer_off ");
        let Some(needs) = needs.map(|name| self.world.layer(name)) else {
            return false;
        };
        let would = |p: &Press| {
            self.block().rules().iter().any(|r| r.key == p.key
            && matches!(r.action, Action::TapHold { hold: Hold::Layer(l), .. } if l == needs))
        };
        let presses = self.world.presses.iter().zip(self.all);
        presses
            .filter(|(p, _)| p.name() == said.get("first") && p.nth < me.nth && p.is_down(me.down))
            .any(|(p, told)| {
                would(p)
                    && told.because.first().is_some_and(|b| {
                        let hand = b.get("other") == said.get("other");
                        match said.name {
                            "was_tap_hand" => {
                                ["tap_hand", "nothing_hand"].contains(&b.name) && hand
                            }
                            "was_tap_soon" => ["tap_soon", "nothing_soon"].contains(&b.name),
                            _ => ["tap", "nothing", "tap_never", "nothing_never"].contains(&b.name),
                        }
                    })
            })
    }

    fn decided(&self, said: &Said) -> bool {
        let me = self.me();
        let after = |at: u64| at >= me.down && shown(at - me.down) == said.get("after");
        let later = |p: &Press| p.nth > me.nth && p.is_down(p.down) && me.is_down(p.down);
        let soon = |typing: &Action| matches!(typing, Action::TapHold { pause, .. } if shown(*pause) == said.get("pause"));
        match said.name {
            "tap" | "nothing" => {
                let taps = said.name == "tap";
                let adds =
                    !taps || Self::adds_up(said.get("limit"), said.get("after"), said.get("short"));
                me.up.is_some_and(after) && self.limited(said, Some(taps)) && adds
            }
            "tap_never" | "nothing_never" => {
                me.up.is_some_and(after) && self.unlimited(Some(said.name == "tap_never"))
            }
            "rolled" => self.other(said.get("over"), |p| {
                p.nth > me.nth
                    && me
                        .up
                        .is_some_and(|up| p.down <= up && p.up.is_none_or(|p| p >= up))
            }),
            "hold_rolled" => self.other(said.get("other"), |p| {
                let first = |up| up >= me.down && me.up.is_none_or(|mine| mine >= up);
                p.nth < me.nth && p.up.is_some_and(first)
            }),
            "hold_pressed" => {
                let asks = |a: &Action| {
                    matches!(
                        a,
                        Action::TapHold {
                            typing: Typing::AtOnce,
                            ..
                        }
                    )
                };
                self.tap_holds().any(asks)
                    && self.other(said.get("other"), |p| later(p) && after(p.down))
            }
            "tap_hand" | "nothing_hand" => {
                let asks = |a: &Action| {
                    matches!(a, Action::TapHold { typing: Typing::OtherHand, tap, .. }
                    if tap.is_empty() != (said.name == "tap_hand"))
                };
                self.tap_holds().any(asks)
                    && self.other(said.get("other"), |p| {
                        later(p) && self.same_hand(p) && (after(p.down) || p.up.is_some_and(after))
                    })
            }
            "tap_soon" | "nothing_soon" => {
                let number = |blank| said.get(blank).parse::<f64>().unwrap();
                let typed = self.world.presses.iter().zip(self.all).any(|(p, told)| {
                    let ago = me.down.checked_sub(p.down).map(shown);
                    // What rolling types is typed when the second key is pressed.
                    // A second roll can replace the final explanation of
                    // this hold. The step at the first roll still records it.
                    let rolled = told
                        .steps
                        .iter()
                        .any(|(_, step)| step.name == "hold_rolled");
                    ago.as_deref() == Some(said.get("ago"))
                        && (rolled || told.steps.iter().any(|(_, s)| types(s)))
                });
                typed && self.tap_holds().any(soon) && number("ago") <= number("pause")
            }
            "hold" => self.tap_holds().any(|a| {
                matches!(a, Action::TapHold { limit, .. }
                if shown(*limit) == said.get("limit") && me.is_down(me.down + limit))
            }),
            "hold_other" => {
                self.limited(said, None)
                    && self.other(said.get("other"), |p| {
                        later(p) && p.up.is_some_and(|up| after(up) && me.is_down(up))
                    })
            }
            "hold_other_never" => {
                self.unlimited(None)
                    && self.other(said.get("other"), |p| {
                        later(p) && p.up.is_some_and(|up| after(up) && me.is_down(up))
                    })
            }
            "hold_many_never" => self.unlimited(None) && self.world.presses.len() > 16,
            _ => self.limited(said, None) && self.world.presses.len() > 16,
        }
    }

    fn waits(&self, at: u64, said: &Said) -> bool {
        let me = self.me();
        let before = |p: &Press| p.nth < me.nth && p.down <= me.down;
        let up = me.up.is_some_and(|up| up <= at);
        match said.name {
            "waits" => self.other(said.get("behind"), |p| {
                before(p) && p.keyboard == me.keyboard
            }),
            "waits_other" => self.other(said.get("behind"), |p| {
                before(p) && p.keyboard != me.keyboard
            }),
            "waits_chord" => self.other(said.get("behind"), |p| before(p) && self.in_time(p, me)),
            "up_waits" => up && self.other(said.get("behind"), before),
            "release_waits" => up && self.other(said.get("behind"), |p| Some(p.down) <= me.up),
            // Its release was seen before this key was decided.
            "still" => self.other(said.get("other"), |p| {
                p.nth < me.nth && p.is_down(me.down) && p.up.is_some_and(|up| up <= at)
            }),
            "still_chord" => self.other(said.get("other"), |p| {
                p.nth > me.nth
                    && p.up.is_some_and(|up| up <= at)
                    && self.other(said.get("first"), |first| {
                        let both =
                            |r: &Rule| [first.key, p.key].iter().all(|a| r.keys().any(|k| k == *a));
                        first.nth < me.nth
                            && self.in_time(first, p)
                            && self.block().rules().iter().any(|r| r.is_chord() && both(r))
                    })
            }),
            "released" => up,
            "repeat" => me.repeats > 0,
            _ => true,
        }
    }

    fn sent(&self, when: Option<u64>, said: &Said) -> bool {
        let me = self.me();
        let at = when.unwrap_or_else(|| self.all[self.at].steps.last().map_or(0, |s| s.0));
        let once = |r: &&Rule| matches!(r.action, Action::Once { modifier, .. } if modifier.name() == Some(said.get("modifier")));
        let mine = || {
            self.block()
                .rules()
                .iter()
                .filter(once)
                .filter(|r| r.key == me.key)
        };
        let typed = |elsewhere: bool| {
            let others = self
                .world
                .presses
                .iter()
                .zip(self.all)
                .filter(|(p, _)| p.nth != me.nth);
            let mut others = others.filter(|(p, _)| !elsewhere || p.keyboard != me.keyboard);
            others.any(|(_, told)| {
                let mut steps = told.steps.iter();
                steps.any(|(t, s)| *t >= me.down && *t <= at && types(s))
            })
        };
        match said.name {
            "layer_on" | "layer_stays" => {
                self.world.layer_was(at, said.get("layer"), true) || self.brief(at)
            }
            "layer_off" => self.world.layer_was(at, said.get("layer"), false) || self.brief(at),
            "sent_down" => self.world.sent_at(at, said.get("key"), true),
            "sent_up" => self.world.sent_at(at, said.get("key"), false),
            "again" | "shared_up" => self.world.was_held(at, said.get("key")) || self.brief(at),
            "shared_down" => {
                when.is_none() || self.world.was_held(at, said.get("key")) || self.brief(at)
            }
            "once_used" => mine().next().is_some() && typed(false),
            "once_elsewhere" => mine().next().is_some() && typed(true),
            "once_held" => {
                me.up
                    .is_some_and(|up| shown(up - me.down) == said.get("after"))
                    && mine().any(|r| {
                        matches!(r.action, Action::Once { limit, .. }
                    if shown(limit) == said.get("limit") && me.up.unwrap() - me.down >= limit)
                    })
            }
            "once_again" | "latched" => mine().next().is_some(),
            "latch_time" => mine().any(|r| {
                matches!(r.action, Action::Once { timeout, .. }
                if timeout > 0 && me.up.is_some_and(|up| at >= up + timeout))
            }),
            "latch_again" => {
                mine().next().is_some() && self.other(me.name(), |p| p.nth > me.nth && p.down <= at)
            }
            "latch_used" | "latch_cancelled" => mine().next().is_some(),
            "outlasts" => {
                mine().next().is_some() && self.other(said.get("behind"), |p| p.down <= at)
            }
            "in_time" => self
                .world
                .presses
                .iter()
                .any(|p| p.nth < me.nth && p.up.is_some_and(|up| up <= at)),
            _ => false,
        }
    }

    /// Several keys were handled in this moment, and what one of them did can be
    /// over at its end.
    fn brief(&self, at: u64) -> bool {
        let then = self
            .all
            .iter()
            .flat_map(|t| &t.steps)
            .filter(|(t, _)| *t == at);
        then.filter(|(_, s)| ["layer_on", "layer_off", "sent_down", "sent_up"].contains(&s.name))
            .count()
            > 1
    }

    /// What several sentences of one card claim together.
    pub fn together(&self) -> Result<(), TestCaseError> {
        let (me, told) = (self.me(), &self.all[self.at]);
        let count = |name: &str| told.steps.iter().filter(|(_, s)| s.name == name).count();
        prop_assert_eq!(count("repeat"), me.repeats);
        prop_assert!(count("released") <= 1);
        // Said once for each key that still counts.
        for (_, said) in told
            .steps
            .iter()
            .filter(|(_, s)| s.name.starts_with("still"))
        {
            let same = told.steps.iter().filter(|(_, s)| s == said).count();
            let all = self.world.presses.iter().chain(&self.world.before);
            let such = all.filter(|p| {
                p.name() == said.get("other") && (p.is_down(me.down) || p.nth > me.nth)
            });
            prop_assert!(same <= such.count(), "told twice: {:?}", said);
        }
        Ok(())
    }
}
