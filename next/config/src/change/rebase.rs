//! Fits changes to a configuration that changed meanwhile.
//!
//! Of the order in which rules are tried nothing is known but what follows what,
//! so if both sides changed an order, this side's is made and that is no
//! conflict.

use keyrx_engine::{Action, Keymap};

use super::draft::{keys_of, usual_keyboard, usual_rule, when_of, Draft, Renamed, When};
use super::{Change, Changes, KeyboardIs, Place, RuleIs, There};
use crate::layers::Layers;

/// Every change is in one of the three lists.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rebased {
    /// To be made, in this order. `was` is what the new configuration says, and
    /// if both sides changed other options of a rule, `now` has both.
    pub applies: Changes,
    /// Both sides changed the same to something different. The layers are those
    /// of `applies`.
    pub conflicts: Vec<Conflict>,
    /// The other side did the same.
    pub already_there: Changes,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Conflict {
    pub change: Change,
    /// What the new configuration says there.
    pub there: There,
    /// The options that both sides changed, by their names in the file; empty
    /// if both changed what the key does altogether.
    pub options: Vec<&'static str>,
    /// To be made after `applies` if this side wins. `None` if only the other
    /// side can: the keyboard is not there, or has rules this side never saw.
    pub mine: Option<Change>,
}

/// What becomes of `changes` when they are made in `base` instead of the
/// configuration they were found in.
#[must_use]
pub fn rebase(changes: &Changes, base: &Keymap) -> Rebased {
    let mut draft = Draft::new(base, Layers::default());
    let renamed = Renamed::new(&changes.layers, &mut draft.layers);
    let (mut applies, mut already, mut conflicts) = (Vec::new(), Vec::new(), Vec::new());
    let mut list = changes.list.clone();
    list.iter_mut().for_each(|change| renamed.change(change));
    for change in &list {
        match judge(&draft, change.clone(), &list) {
            Judged::Applies(change) => {
                draft.make(&change);
                applies.push(change);
            }
            Judged::Already(change) => already.push(change),
            Judged::Conflict(conflict) => conflicts.push(*conflict),
        }
    }
    let layers = draft.layers.names();
    let list = |list| Changes {
        layers: layers.clone(),
        list,
    };
    Rebased {
        applies: list(applies),
        conflicts,
        already_there: list(already),
    }
}

enum Judged {
    Applies(Change),
    Already(Change),
    Conflict(Box<Conflict>),
}

fn judge(draft: &Draft, change: Change, all: &[Change]) -> Judged {
    let Some(there) = draft.there(&change) else {
        // A rule that does the same and is where it should be, or a keyboard.
        let only_place = !matches!(&change, Change::Rule { was: Some(w), now: Some(n), .. } if w.action != n.action);
        if only_place && is_in_place(draft, &change, all) {
            return Judged::Already(change);
        }
        return Judged::Applies(change);
    };
    if let (
        Change::Rule {
            was: Some(was),
            now: Some(now),
            ..
        },
        There::Rule(Some(there)),
    ) = (&change, &there)
    {
        let moves = was.before != now.before && !is_in_place(draft, &change, all);
        if now.action == *there && moves {
            return Judged::Applies(on_top(&change, there, Some(there.clone())));
        }
    }
    let only_moves = match &change {
        Change::Rule {
            was: Some(was),
            now: Some(now),
            ..
        } => was.action == now.action,
        Change::Keyboard { was, now, .. } => was.is_some() && now.is_some(),
        _ => false,
    };
    let is_done = match (&change, &there) {
        // What is gone needs no place.
        (_, There::Rule(None) | There::Keyboard(false)) if only_moves => true,
        (Change::Rule { now, .. }, There::Rule(there)) => {
            now.as_ref().map(|n| &n.action) == there.as_ref()
        }
        (Change::ChordTime { now, .. }, There::ChordTime(there)) => now == there,
        (Change::ExactModifiers { now, .. }, There::ExactModifiers(there)) => now == there,
        (Change::Hand { now, .. }, There::Hand(there)) => now == there,
        (Change::Keyboard { now, .. }, There::Keyboard(there)) => now.is_some() == *there,
        // Without the keyboard, whatever should go from it is gone.
        (Change::Rule { now, .. }, There::Keyboard(false)) => now.is_none(),
        (Change::Hand { now, .. }, There::Keyboard(false)) => now.is_none(),
        (Change::ExactModifiers { now, .. }, There::Keyboard(false)) => !now,
        (Change::ChordTime { now, .. }, There::Keyboard(false)) => {
            *now == keyrx_engine::USUAL_CHORD_TIME
        }
        _ => false,
    };
    if is_done {
        return Judged::Already(change);
    }
    let (options, mine) = match (&change, &there) {
        (Change::Rule { was, now, .. }, There::Rule(Some(there))) => {
            let (action, both) = merged(was.as_ref(), now.as_ref(), there);
            let merged = both.as_ref().is_some_and(Vec::is_empty);
            let mine = on_top(&change, there, action);
            if merged && matches!(&mine, Change::Rule { was, now, .. } if was == now) {
                return Judged::Already(change);
            }
            if merged {
                return Judged::Applies(mine);
            }
            (both.unwrap_or_default(), Some(mine))
        }
        (Change::Rule { at, now, .. }, There::Rule(None)) => {
            let (at, now) = (at.clone(), now.clone());
            let was = None;
            (Vec::new(), Some(Change::Rule { at, was, now }))
        }
        (_, There::ChordTime(_) | There::ExactModifiers(_) | There::Hand(_)) => {
            (Vec::new(), with_was(&change, &there))
        }
        _ => (Vec::new(), None),
    };
    Judged::Conflict(Box::new(Conflict {
        change,
        there,
        options,
        mine,
    }))
}

/// Whether a rule or a keyboard is already where `change` wants it: nothing is
/// in between but what `all` puts there, too.
fn is_in_place(draft: &Draft, change: &Change, all: &[Change]) -> bool {
    match change {
        Change::Keyboard {
            keyboard,
            was: Some(_),
            now: Some(now),
        } => keyboard_in_place(draft, keyboard, now, all).unwrap_or(false),
        Change::Rule {
            at,
            was: Some(_),
            now: Some(now),
        } => rule_in_place(draft, at, now, all).unwrap_or(false),
        _ => false,
    }
}

fn keyboard_in_place(draft: &Draft, own: &str, now: &KeyboardIs, all: &[Change]) -> Option<bool> {
    let mut others: Vec<&str> = draft.blocks.iter().map(|b| b.pattern.as_str()).collect();
    let at = others.iter().position(|p| *p == own)?;
    others.remove(at);
    let next = now.before.as_ref();
    let said = next.and_then(|n| others.iter().position(|p| p == n));
    let wanted = said.unwrap_or_else(|| usual_keyboard(others.iter().copied(), own));
    let placed = |name: &&str| {
        let one = |c: &Change| matches!(c, Change::Keyboard { keyboard, .. } if keyboard == name);
        all.iter().any(one)
    };
    Some(others.get(at..wanted)?.iter().all(placed))
}

fn rule_in_place(draft: &Draft, place: &Place, now: &RuleIs, all: &[Change]) -> Option<bool> {
    let keys = keys_of(place.keys.iter().copied());
    let tried = draft.block(&place.keyboard)?.rules.get(&keys)?;
    let when = when_of(&place.when);
    let at = tried.iter().position(|r| r.when == when)?;
    let mut others: Vec<_> = tried.iter().collect();
    others.remove(at);
    let next = now.before.as_deref().map(when_of);
    let said = next.and_then(|n| others.iter().position(|r| r.when == n));
    let terms = others.iter().map(|r| r.rule.when.as_slice());
    let wanted = said.unwrap_or_else(|| usual_rule(terms, &place.when));
    let placed = |when: &When| {
        let one = |c: &Change| {
            matches!(c, Change::Rule { at, .. } if at.keyboard == place.keyboard
                && keys_of(at.keys.iter().copied()) == keys
                && when_of(&at.when) == *when)
        };
        all.iter().any(one)
    };
    let between = others.get(at..wanted)?;
    Some(between.iter().all(|r| placed(&r.when)))
}

fn with_was(change: &Change, there: &There) -> Option<Change> {
    let mut mine = change.clone();
    match (&mut mine, there) {
        (Change::ChordTime { was, .. }, There::ChordTime(there)) => *was = *there,
        (Change::ExactModifiers { was, .. }, There::ExactModifiers(there)) => *was = *there,
        (Change::Hand { was, .. }, There::Hand(there)) => *was = *there,
        _ => return None,
    }
    Some(mine)
}

/// The same change for a rule that does `there` now.
fn on_top(change: &Change, there: &Action, action: Option<Action>) -> Change {
    let Change::Rule { at, was, now } = change else {
        return change.clone();
    };
    let before = |is: &Option<RuleIs>| is.as_ref().and_then(|is| is.before.clone());
    // A new rule for a case that has one: it stays where it is.
    let now_before = if was.is_some() { before(now) } else { None };
    Change::Rule {
        at: at.clone(),
        was: Some(RuleIs {
            action: there.clone(),
            before: before(was),
        }),
        now: action.map(|action| RuleIs {
            action,
            before: now_before,
        }),
    }
}

/// What a rule does with the changes of both sides, this side winning, and the
/// options that both changed. No list if they cannot be told apart.
fn merged(
    was: Option<&RuleIs>,
    now: Option<&RuleIs>,
    there: &Action,
) -> (Option<Action>, Option<Vec<&'static str>>) {
    let Some(now) = now else {
        return (None, None);
    };
    let Some(was) = was else {
        return (Some(now.action.clone()), None);
    };
    let mut both = Vec::new();
    let action = options(&was.action, &now.action, there, &mut both);
    match action {
        Some(action) => (Some(action), Some(both)),
        None => (Some(now.action.clone()), None),
    }
}

/// The value that one side changed; this one if both did.
fn pick<T: PartialEq + Clone>(
    name: &'static str,
    (was, now, there): (&T, &T, &T),
    both: &mut Vec<&'static str>,
) -> T {
    if now == was {
        return there.clone();
    }
    if there != was && there != now {
        both.push(name);
    }
    now.clone()
}

fn options(
    was: &Action,
    now: &Action,
    there: &Action,
    both: &mut Vec<&'static str>,
) -> Option<Action> {
    if was == now {
        return Some(there.clone()); // Only its place changed.
    }
    match (was, now, there) {
        (
            Action::TapHold {
                tap: t0,
                hold: h0,
                limit: l0,
                typing: y0,
                pause: p0,
            },
            Action::TapHold {
                tap: t1,
                hold: h1,
                limit: l1,
                typing: y1,
                pause: p1,
            },
            Action::TapHold {
                tap: t2,
                hold: h2,
                limit: l2,
                typing: y2,
                pause: p2,
            },
        ) => Some(Action::TapHold {
            tap: pick("tap", (t0, t1, t2), both),
            hold: pick("hold", (h0, h1, h2), both),
            limit: pick("after", (l0, l1, l2), both),
            typing: pick("typing", (y0, y1, y2), both),
            pause: pick("pause", (p0, p1, p2), both),
        }),
        (
            Action::Once {
                modifier: m0,
                timeout: t0,
                limit: l0,
            },
            Action::Once {
                modifier: m1,
                timeout: t1,
                limit: l1,
            },
            Action::Once {
                modifier: m2,
                timeout: t2,
                limit: l2,
            },
        ) => Some(Action::Once {
            modifier: pick("once", (m0, m1, m2), both),
            timeout: pick("within", (t0, t1, t2), both),
            limit: pick("after", (l0, l1, l2), both),
        }),
        _ => None,
    }
}
