//! What a configuration says, and wishes for another one.

use std::collections::{BTreeMap, BTreeSet};

use keyrx_config::Change;
use keyrx_engine::{
    Action, Block, Hand, Hold, Key, Keymap, LayerId, Modifier, Rule, Term, Typing, NEVER,
};

use crate::ugly::{Noise, BOARDS, KEYS};

/// Every keyboard with its times, hands, and the rules for each set of keys in
/// the order the engine tries them.
pub type Said = Vec<(
    String,
    (u64, bool),
    BTreeSet<String>,
    BTreeMap<String, Vec<String>>,
)>;

fn term(layers: &[String], term: &Term) -> String {
    match term {
        Term::Layer(id, on) => format!("layer {} {on}", layers[usize::from(id.0)]),
        Term::Language(tag, is) => format!("language {} {is}", tag.to_lowercase()),
        Term::App(names, is) => {
            let names: BTreeSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
            format!("app {names:?} {is}")
        }
        Term::Device(name) => format!("device {}", name.to_lowercase()),
        Term::Ime(_) | Term::Held(..) => format!("{term:?}"),
    }
}

pub fn when(layers: &[String], terms: &[Term]) -> BTreeSet<String> {
    terms.iter().map(|t| term(layers, t)).collect()
}

pub fn action(layers: &[String], action: &Action) -> String {
    let name = |id: &LayerId| layers[usize::from(id.0)].clone();
    match action {
        Action::Layer(id) => format!("layer {}", name(id)),
        Action::Toggle(id) => format!("toggle {}", name(id)),
        Action::TapHold {
            hold: Hold::Layer(id),
            tap,
            limit,
            typing,
            pause,
        } => {
            format!("{tap:?} {} {limit} {typing:?} {pause}", name(id))
        }
        _ => format!("{action:?}"),
    }
}

pub fn keys(rule: &Rule) -> String {
    let keys: BTreeSet<Key> = rule.keys().collect();
    format!("{keys:?}")
}

pub fn says(keymap: &Keymap) -> Said {
    let block = |b: &Block| {
        let mut rules: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let singles = KEYS
            .iter()
            .flat_map(|k| b.candidates(Key::from_name(k).unwrap()));
        for (_, r) in singles.chain(b.chords()) {
            let said = format!(
                "{:?}: {}",
                when(&keymap.layers, &r.when),
                action(&keymap.layers, &r.action)
            );
            rules.entry(keys(r)).or_default().push(said);
        }
        let hands = b.hands().iter().map(|h| format!("{h:?}")).collect();
        let settings = (b.chord_time(), b.exact_modifiers());
        (b.pattern.clone(), settings, hands, rules)
    };
    keymap.blocks.iter().map(block).collect()
}

/// The lines where something begins, as far as a keymap tells.
pub fn starts(keymap: &Keymap) -> Vec<usize> {
    let rules = keymap.blocks.iter().flat_map(|b| b.rules());
    let mut lines: Vec<usize> = rules.map(|r| r.line as usize).collect();
    lines.sort_unstable();
    // Several in one line or in braces: nothing is said about them.
    let twice: Vec<usize> = lines
        .windows(2)
        .filter(|w| w[0] == w[1])
        .map(|w| w[0])
        .collect();
    lines.retain(|l| !twice.contains(l));
    lines
}

/// The lines of the rules that `change` is about: if a rule comes or goes, all
/// for its keys that have conditions can get another place.
pub fn lines_of(keymap: &Keymap, layers: &[String], change: &Change) -> Vec<usize> {
    let Change::Rule { at, was, now } = change else {
        return Vec::new();
    };
    let wanted: BTreeSet<Key> = at.keys.iter().copied().collect();
    let rules = keymap.blocks.iter().filter(|b| b.pattern == at.keyboard);
    let rules = rules.flat_map(|b| b.rules());
    let more = was.is_none() || now.is_none();
    let same = |r: &&Rule| {
        r.keys().collect::<BTreeSet<_>>() == wanted
            && (more && !r.when.is_empty()
                || when(&keymap.layers, &r.when) == when(layers, &at.when))
    };
    rules.filter(same).map(|r| r.line as usize).collect()
}

/// Whether there is a rule for just these keys.
pub fn has_keys(block: &Block, keys: &[Key]) -> bool {
    let wanted: BTreeSet<Key> = keys.iter().copied().collect();
    let mut rules = block.rules().iter();
    rules.any(|r| r.keys().collect::<BTreeSet<_>>() == wanted)
}

fn key(noise: &mut Noise) -> Key {
    Key::from_name(KEYS[noise.pick(KEYS.len())]).unwrap()
}

fn new_action(noise: &mut Noise) -> Action {
    let layer = LayerId(u16::try_from(noise.pick(2)).unwrap());
    match noise.pick(7) {
        0 | 1 => Action::Keys(vec![key(noise)]),
        5 => Action::Unshifted(vec![key(noise)]),
        2 => Action::Type(vec![key(noise), key(noise)]),
        3 => Action::Layer(layer),
        4 => Action::Toggle(layer),
        _ => Action::TapHold {
            tap: vec![key(noise)],
            hold: Hold::Layer(layer),
            limit: 180_000,
            typing: Typing::OtherHand,
            pause: 0,
        },
    }
}

/// One option or the whole action becomes another.
fn change_action(action: &mut Action, noise: &mut Noise) {
    match action {
        Action::TapHold {
            tap,
            hold,
            limit,
            typing,
            pause,
        } => match noise.pick(6) {
            0 => {
                *tap = if tap.is_empty() {
                    vec![Key::from_name("LCtrl").unwrap(), key(noise)]
                } else {
                    Vec::new()
                }
            }
            1 => *hold = Hold::Key(key(noise)),
            2 => *limit = [200_000, 90_000, NEVER][noise.pick(3)],
            3 => *typing = [Typing::Decides, Typing::AtOnce, Typing::Ignored][noise.pick(3)],
            4 => *pause = [0, 70_000][noise.pick(2)],
            _ => *action = new_action(noise),
        },
        Action::Once { timeout, limit, .. } if noise.pick(3) > 0 => {
            *(if noise.pick(2) == 0 { timeout } else { limit }) = 77_000;
        }
        _ => *action = new_action(noise),
    }
}

fn change_rules(rules: &mut Vec<Rule>, noise: &mut Noise) {
    let count = rules.len();
    match noise.pick(8) {
        0 | 1 if count > 0 => {
            rules.remove(noise.pick(count));
        }
        2 if count > 1 => {
            let rule = rules.remove(noise.pick(count));
            rules.insert(noise.pick(count), rule);
        }
        3 | 4 if count > 0 => change_action(&mut rules[noise.pick(count)].action, noise),
        5 if count > 0 => {
            // The last ones of some conditions, or of all.
            let like = rules[noise.pick(count)].when.clone();
            rules.retain(|r| r.when != like);
        }
        _ => {
            let when = match noise.pick(5) {
                4 => vec![
                    Term::Held(Modifier::Ctrl, true),
                    Term::Held(Modifier::Shift, false),
                ],
                0 => vec![Term::Layer(LayerId(0), true)],
                1 => vec![Term::Ime(false)],
                2 if count > 0 => rules[noise.pick(count)].when.clone(),
                _ => Vec::new(),
            };
            let (key, other) = (key(noise), key(noise));
            let with = if noise.pick(3) == 0 && key != other {
                vec![other]
            } else {
                Vec::new()
            };
            let mut action = new_action(noise);
            if !with.is_empty() && !action.can_be_chord() {
                action = Action::Keys(vec![key]);
            }
            rules.insert(
                noise.pick(count + 1),
                Rule {
                    key,
                    with,
                    when,
                    action,
                    line: 0,
                },
            );
        }
    }
}

/// A few changes such as a window makes.
pub fn wished(keymap: &Keymap, noise: &mut Noise) -> Keymap {
    let mut goal = keymap.clone();
    while goal.layers.len() < 2 {
        goal.layers
            .push(["nav", "other"][goal.layers.len()].to_owned());
    }
    if goal.layers[0] == goal.layers[1] {
        goal.layers[1] = "third".into();
    }
    for _ in 0..=noise.pick(5) {
        let count = goal.blocks.len();
        let at = noise.pick(count);
        match noise.pick(13) {
            0 if count > 1 => drop(goal.blocks.remove(at)),
            1 if count > 1 => goal.blocks.swap(0, at),
            2 | 3 => {
                let pattern = BOARDS[noise.pick(3)];
                if goal.blocks.iter().all(|b| b.pattern != pattern) {
                    let like = goal.blocks[at].clone();
                    let new = Block::new(pattern.into(), like.rules().to_vec())
                        .with_chord_time(like.chord_time())
                        .with_exact_modifiers(like.exact_modifiers())
                        .with_hands(like.hands().to_vec());
                    goal.blocks.insert(at, new);
                }
            }
            4 => {
                let block = goal.blocks[at].clone();
                goal.blocks[at] = block.with_chord_time([50_000, 60_000, 75_000][noise.pick(3)]);
            }
            6 => {
                let block = goal.blocks[at].clone();
                goal.blocks[at] = block.with_exact_modifiers(noise.pick(2) == 0);
            }
            5 => {
                let block = goal.blocks[at].clone();
                let mut hands = block.hands().to_vec();
                let key = key(noise);
                hands.retain(|h| h.0 != key);
                match noise.pick(5) {
                    0 => hands.clear(),
                    1 => hands.push((key, Hand::Either)),
                    2 => hands.push((key, Hand::Right)),
                    _ => hands.push((key, Hand::Left)),
                }
                goal.blocks[at] = block.with_hands(hands);
            }
            _ => {
                let block = &goal.blocks[at];
                let mut rules = block.rules().to_vec();
                change_rules(&mut rules, noise);
                goal.blocks[at] = Block::new(block.pattern.clone(), distinct(rules))
                    .with_chord_time(block.chord_time())
                    .with_exact_modifiers(block.exact_modifiers())
                    .with_hands(block.hands().to_vec());
            }
        }
    }
    // Behind the one for all keyboards no other is ever used.
    goal.blocks.sort_by_key(|b| b.pattern == "*");
    goal
}

/// Without a second rule for the same case, which would never be used.
fn distinct(rules: Vec<Rule>) -> Vec<Rule> {
    let mut all: Vec<Rule> = Vec::new();
    for rule in rules {
        let same = |r: &Rule| {
            let within =
                |a: &Rule, b: &Rule| a.when.iter().all(|t| b.when.iter().any(|u| t.same_as(u)));
            r.same_keys(&rule) && within(r, &rule) && within(&rule, r)
        };
        if !all.iter().any(same) {
            all.push(rule);
        }
    }
    all
}
