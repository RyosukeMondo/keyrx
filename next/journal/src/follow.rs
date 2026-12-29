//! Which press of a key each decision of the engine is about.
//!
//! One key can be pressed again while an earlier press of it still waits, and
//! be released without ever having been pressed (it was down before). So a
//! press is known by the number of its event, never by the name of its key.

use keyrx_engine::{
    Action, Decision, DeviceId, Ended, Engine, Hold, Key, Keymap, Micros, Outcome, Rule, RuleId,
    Skipped, Term, Why,
};

/// A key that went down.
#[derive(Clone, Debug)]
pub struct Press {
    pub key: Key,
    pub keyboard: DeviceId,
    /// The number of its event.
    pub nth: u64,
    pub pressed: Micros,
    /// When it was released, even if that is still to be handled.
    pub released: Option<Micros>,
    /// The number of the event that released it.
    released_by: Option<u64>,
    /// Its rule was looked for, or it waits for a chord.
    pub handled: bool,
    pub decided: bool,
    /// Its keyboard was unplugged before it was decided.
    pub cut_off: bool,
    /// A modifier it left waits for the next key.
    latched: bool,
    /// The first key of the chord it is part of.
    chord_of: Option<Key>,
    /// It waits for a chord, together with these, the first being itself.
    pub gathered: Vec<Key>,
    /// The same after the end of that wait.
    pub waited_with: Vec<Key>,
    /// Chords that it did not begin.
    pub could_begin: Vec<RuleId>,
    rule: Option<RuleId>,
    /// Rules that did not apply.
    pub skipped: Vec<Skipped>,
    /// The undecided press it waited for last.
    behind: Option<usize>,
    /// What it became and why, if it is a tap-hold key.
    became: Option<(Outcome, Why)>,
    /// The releases of earlier keys that wait for it.
    still: Vec<u64>,
}

/// Why a key that was released while another was undecided counts for that one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Still {
    /// It was down when the other was pressed.
    WasDown,
    /// It was pressed later, but completed a chord that this key had begun before.
    ChordOf(Key),
}

/// A key that was undecided when another was pressed, and would have switched
/// a layer on for it, but became a tap.
#[derive(Clone, Copy, Debug)]
pub struct WasTap {
    pub press: usize,
    pub key: Key,
    pub keyboard: DeviceId,
    pub why: Why,
    /// The rule that needed the layer, and the number of that condition.
    pub rule: RuleId,
    pub term: u16,
}

/// The presses a decision is about.
#[derive(Clone, Copy, Default, Debug)]
pub struct Whose {
    /// `None` for the release of a key that was never seen going down.
    pub press: Option<usize>,
    /// The other one, for a decision about two keys: the undecided key that
    /// this one waits for, or the first key of a chord.
    pub other: Option<usize>,
    /// This one is released, but still counts for `other`. Told once for each.
    pub still: Option<Still>,
}

/// Follows the decisions of one engine in order.
pub struct Follow<'k> {
    keymap: &'k Keymap,
    blocks: Vec<Option<usize>>,
    /// In the order pressed.
    pub presses: Vec<Press>,
    current: Option<usize>,
    /// The press whose one-shot modifier is being released meanwhile.
    ending: Option<usize>,
}

impl<'k> Follow<'k> {
    /// `engine` has the keyboards; `keymap` is the one it has, too.
    #[must_use]
    pub fn new(engine: &Engine, keymap: &'k Keymap) -> Self {
        let ids = (0..engine.keyboards().count()).filter_map(|id| u16::try_from(id).ok());
        Self {
            keymap,
            blocks: ids.map(|id| engine.block_of(DeviceId(id))).collect(),
            presses: Vec::new(),
            current: None,
            ending: None,
        }
    }

    /// The place of the keyboard's block in the keymap.
    #[must_use]
    pub fn block(&self, on: DeviceId) -> Option<usize> {
        self.blocks.get(usize::from(on.0)).copied()?
    }

    #[must_use]
    pub fn rule(&self, on: DeviceId, id: RuleId) -> Option<&'k Rule> {
        self.keymap.blocks.get(self.block(on)?)?.rule(id)
    }

    /// The engine was called again.
    pub fn next_call(&mut self) {
        (self.current, self.ending) = (None, None);
    }

    /// The keyboard was unplugged: its keys are up and nothing more is decided
    /// about them. Comes after the decisions of that call.
    pub fn unplugged(&mut self, at: Micros, on: DeviceId) {
        for press in self.presses.iter_mut().filter(|p| p.keyboard == on) {
            press.released = press.released.or(Some(at));
            press.cut_off = !press.decided;
        }
    }

    /// Takes in the next decision.
    pub fn see(&mut self, at: Micros, on: DeviceId, decision: Decision) -> Whose {
        let mut other = None;
        let mut still = None;
        match decision {
            Decision::Waits {
                key,
                press,
                behind,
                on: keyboard,
                since,
                nth,
            } => {
                self.event(on, (key, press, nth), since);
                other = self.undecided(keyboard, behind);
                if press {
                    self.now(|p| p.behind = other);
                    if let Some(first) = other.and_then(|at| self.presses.get_mut(at)) {
                        if !first.gathered.is_empty() {
                            first.gathered.push(key);
                        }
                    }
                } else {
                    still = self.still((on, key, nth), other);
                }
            }
            Decision::Gathers { key, .. } => self.now(|p| p.gathered = vec![key]),
            Decision::CouldBegin { key, rule } => {
                self.current = self.undecided(on, key);
                self.now(|p| p.could_begin.push(rule));
            }
            Decision::Skipped(skipped) => self.now(|p| p.skipped.push(skipped)),
            Decision::Resumes { key, press, nth } => self.event(on, (key, press, nth), at),
            Decision::Input { key, press, nth } => {
                self.event(on, (key, press, nth), at);
                self.now(|p| p.handled = true);
            }
            Decision::Joins {
                key, first, nth, ..
            } => {
                other = self.undecided(on, first);
                self.event(on, (key, true, nth), at);
                self.now(|p| (p.handled, p.decided, p.chord_of) = (true, true, Some(first)));
            }
            Decision::Rolled {
                key,
                over,
                on: keyboard,
                nth,
            } => {
                self.event(on, (key, false, nth), at);
                other = self.undecided(keyboard, over);
            }
            Decision::Repeat { key } => self.current = self.down(on, key),
            Decision::TooLate { key, first, .. } => {
                self.current = self.latest(on, key);
                other = self.latest(on, first);
            }
            Decision::Alone { key, .. } | Decision::Chord { key } => {
                self.current = self.undecided(on, key);
                self.now(|p| p.waited_with = core::mem::take(&mut p.gathered));
            }
            Decision::Decided {
                key, outcome, why, ..
            } => {
                self.current = self.undecided(on, key);
                self.now(|p| (p.decided, p.became) = (true, Some((outcome, why))));
            }
            Decision::Matched { rule } => {
                let decided = !self.is_tap_hold(on, rule);
                self.now(|p| (p.decided, p.rule) = (decided, Some(rule)));
            }
            Decision::PassedThrough { .. } | Decision::NotLatched { .. } => {
                self.now(|p| p.decided = true);
            }
            Decision::Latched { .. } => self.now(|p| p.latched = true),
            Decision::Outlasts {
                key,
                behind,
                on: keyboard,
                ..
            } => {
                let whose = Whose {
                    press: self.latched(on, key),
                    other: self.undecided(keyboard, behind),
                    still: None,
                };
                self.current = whose.other;
                return whose;
            }
            Decision::Unlatched { .. } | Decision::Sent { .. } | Decision::Shared { .. } => {
                return self.aside(on, decision);
            }
            _ => {}
        }
        let press = self.current;
        Whose {
            press,
            other,
            still,
        }
    }

    /// Whether the key whose release `nth` waits for the press `other` counts
    /// for that one, and why. A key that was not seen going down was down
    /// before the start.
    fn still(
        &mut self,
        (on, key, nth): (DeviceId, Key, u64),
        other: Option<usize>,
    ) -> Option<Still> {
        let released = self.current.and_then(|at| self.presses.get(at));
        let unseen = self.latest(on, key).is_none();
        let first = other.and_then(|at| self.presses.get(at))?;
        let still = match released {
            None => unseen.then_some(Still::WasDown),
            Some(p) if !p.handled => None,
            Some(p) if p.nth < first.nth => Some(Still::WasDown),
            Some(p) => p.chord_of.map(Still::ChordOf),
        }?;
        let first = other.and_then(|at| self.presses.get_mut(at))?;
        if first.still.contains(&nth) {
            return None;
        }
        first.still.push(nth);
        Some(still)
    }

    /// The key to blame if no rule applied to the press `at` because a layer
    /// was off.
    #[must_use]
    pub fn was_tap(&self, at: usize) -> Option<WasTap> {
        let press = self.presses.get(at)?;
        let (behind, on) = (press.behind?, press.keyboard);
        let first = self.presses.get(behind)?;
        let (outcome, why) = first.became?;
        let action = &self.rule(first.keyboard, first.rule?)?.action;
        let Action::TapHold {
            hold: Hold::Layer(layer),
            ..
        } = action
        else {
            return None;
        };
        let needs = |skipped: &&Skipped| {
            let term = self
                .rule(on, skipped.rule)
                .and_then(|r| r.when.get(usize::from(skipped.term)));
            matches!(term, Some(Term::Layer(id, true)) if id == layer)
        };
        let &Skipped { rule, term, .. } = press.skipped.iter().rev().find(needs)?;
        (outcome != Outcome::Hold).then_some(WasTap {
            press: behind,
            key: first.key,
            keyboard: first.keyboard,
            why,
            rule,
            term,
        })
    }

    /// A one-shot modifier ends while another key is handled, and what it sent
    /// goes up.
    fn aside(&mut self, on: DeviceId, decision: Decision) -> Whose {
        if let Decision::Unlatched { key, .. } = decision {
            self.ending = self.latched(on, key);
            if let Some(press) = self.ending.and_then(|at| self.presses.get_mut(at)) {
                press.latched = false;
            }
        }
        let press = self.ending.or(self.current);
        // One that is pressed again sends nothing: the key holds it now.
        let ended = Ended::PressedAgain;
        let over = !matches!(decision, Decision::Unlatched { ended: e, .. } if e != ended);
        if over {
            self.ending = None;
        }
        Whose {
            press,
            ..Whose::default()
        }
    }

    fn now(&mut self, change: impl FnOnce(&mut Press)) {
        if let Some(press) = self.current.and_then(|at| self.presses.get_mut(at)) {
            change(press);
        }
    }

    /// The press with the number `nth`, or the one that its release ends.
    fn event(&mut self, on: DeviceId, (key, press, nth): (Key, bool, u64), at: Micros) {
        if press {
            let known = self.presses.iter().rposition(|p| p.nth == nth);
            self.current = known.or_else(|| Some(self.start(on, key, nth, at)));
            return;
        }
        let before = |p: &Press| p.key == key && p.keyboard == on && p.nth < nth;
        let last = self.presses.iter().rposition(before);
        let free = |p: &Press| p.released_by.is_none_or(|by| by == nth);
        self.current = last.filter(|&at| self.presses.get(at).is_some_and(free));
        self.now(|p| {
            p.released_by = Some(nth);
            p.released = p.released.or(Some(at));
        });
    }

    fn start(&mut self, keyboard: DeviceId, key: Key, nth: u64, pressed: Micros) -> usize {
        self.presses.push(Press {
            key,
            keyboard,
            nth,
            pressed,
            released: None,
            released_by: None,
            handled: false,
            decided: false,
            cut_off: false,
            latched: false,
            chord_of: None,
            gathered: Vec::new(),
            waited_with: Vec::new(),
            could_begin: Vec::new(),
            rule: None,
            skipped: Vec::new(),
            behind: None,
            became: None,
            still: Vec::new(),
        });
        self.presses.len() - 1
    }

    fn latest(&self, on: DeviceId, key: Key) -> Option<usize> {
        let same = |p: &Press| p.key == key && p.keyboard == on;
        self.presses.iter().rposition(same)
    }

    fn down(&self, on: DeviceId, key: Key) -> Option<usize> {
        let at = self.latest(on, key)?;
        let up = self.presses.get(at)?.released_by.is_some();
        (!up).then_some(at)
    }

    /// Whether the press `at` did not begin the chord `rule` though all its keys
    /// came within the time: one of them had gone to another chord.
    #[must_use]
    pub fn was_taken(&self, at: usize, rule: RuleId, within: Micros) -> bool {
        let Some(first) = self.presses.get(at) else {
            return false;
        };
        let in_time = |p: &&Press| {
            let after = p.pressed.saturating_sub(first.pressed);
            p.keyboard == first.keyboard && p.nth > first.nth && after < within
        };
        let came = |key: Key| {
            let mut others = self.presses.iter().filter(in_time);
            first.waited_with.contains(&key) || others.any(|p| p.key == key)
        };
        let rule = self.rule(first.keyboard, rule);
        rule.is_some_and(|r| r.keys().all(came))
    }

    /// Whether the press `at` still waits for a chord.
    #[must_use]
    pub fn gathers(&self, at: Option<usize>) -> bool {
        let press = at.and_then(|at| self.presses.get(at));
        press.is_some_and(|p| !p.gathered.is_empty())
    }

    /// The press of `key` that is handled and not decided, released or not.
    fn undecided(&self, on: DeviceId, key: Key) -> Option<usize> {
        let waits = |p: &Press| p.handled && !p.decided;
        let same = |p: &Press| p.key == key && p.keyboard == on && waits(p);
        self.presses.iter().rposition(same)
    }

    /// The press of the one-shot key `key` that left a modifier waiting.
    fn latched(&self, on: DeviceId, key: Key) -> Option<usize> {
        let made = |p: &Press| p.key == key && p.keyboard == on && p.latched;
        self.presses.iter().rposition(made)
    }

    /// Whether `rule` is decided later than it is found.
    fn is_tap_hold(&self, on: DeviceId, rule: RuleId) -> bool {
        let rule = self.rule(on, rule);
        rule.is_some_and(|r| matches!(r.action, Action::TapHold { .. }))
    }
}
