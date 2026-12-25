//! Rules that cannot apply: the system does not tell keyboards apart, or nobody
//! knows which program is in front.

use std::fmt::{self, Formatter};

use keyrx_engine::{Block, Rule, Term};

use crate::load::{Loaded, Place};
use crate::protocol::{AppRulesOff, Reason, RulesOff};

/// The rules of `loaded` for one keyboard that cannot apply. `why` says the
/// reason for a pattern, or that there is none.
pub fn rules_off(loaded: &Loaded, why: impl Fn(&str) -> Option<Reason>) -> Vec<RulesOff> {
    let why = |pattern: &str| (pattern != "*").then(|| why(pattern)).flatten();
    let devices = |rule: &Rule| {
        let device = |term: &Term| match term {
            Term::Device(pattern) => Some(pattern.clone()),
            _ => None,
        };
        rule.when.iter().filter_map(device).collect::<Vec<_>>()
    };
    let blocks = &loaded.keymap.blocks;
    let asked = |block: &Block| {
        let rules = block.rules().iter().flat_map(devices);
        rules
            .chain([block.pattern.clone()])
            .any(|p| why(&p).is_some())
    };
    // The usual case, and counting lines takes a while.
    if !blocks.iter().any(asked) {
        return Vec::new();
    }
    let mut all = loaded.numbered().1.into_iter();
    let mut off: Vec<RulesOff> = Vec::new();
    for block in blocks {
        let places: Vec<Option<Place>> = all.by_ref().take(block.rules().len()).collect();
        if let Some(reason) = why(&block.pattern) {
            off.push(RulesOff {
                pattern: block.pattern.clone(),
                rules: block.rules().len(),
                places: places.into_iter().flatten().collect(),
                because: reason.to_string(),
                reason,
            });
            continue;
        }
        // Rules for all keyboards that ask for one of them.
        let from = off.len();
        for (rule, place) in block.rules().iter().zip(places) {
            let first = devices(rule).into_iter().find_map(|p| Some((why(&p)?, p)));
            let Some((reason, pattern)) = first else {
                continue;
            };
            let same = off.iter_mut().skip(from).find(|o| o.pattern == pattern);
            if let Some(same) = same {
                same.rules += 1;
                same.places.extend(place);
            } else {
                off.push(RulesOff {
                    pattern,
                    rules: 1,
                    places: place.into_iter().collect(),
                    because: reason.to_string(),
                    reason,
                });
            }
        }
    }
    off
}

/// The rules that ask which program is in front.
#[derive(Clone, Default)]
pub struct AppRules {
    rules: usize,
    places: Vec<Place>,
    everywhere: usize,
}

impl AppRules {
    /// They are off, for this reason.
    pub fn off(&self, reason: Reason) -> AppRulesOff {
        AppRulesOff {
            rules: self.rules,
            places: self.places.clone(),
            everywhere: self.everywhere,
            because: reason.to_string(),
            reason,
        }
    }
}

/// `None` if there are none.
pub fn app_rules(loaded: &Loaded) -> Option<AppRules> {
    let asks = |rule: &Rule, wanted: bool| {
        let mut terms = rule.when.iter();
        terms.any(|term| matches!(term, Term::App(_, is) if *is == wanted))
    };
    let rules = || loaded.keymap.blocks.iter().flat_map(Block::rules);
    if !rules().any(|rule| asks(rule, true) || asks(rule, false)) {
        return None;
    }
    let mut found = AppRules::default();
    for (rule, place) in rules().zip(loaded.numbered().1) {
        if asks(rule, true) {
            found.rules += 1;
            found.places.extend(place);
        } else if asks(rule, false) {
            found.everywhere += 1;
        }
    }
    Some(found)
}

/// For people.
pub fn app_sentence(
    f: &mut Formatter<'_>,
    rules: usize,
    places: &[Place],
    everywhere: usize,
    because: &Reason,
) -> fmt::Result {
    write!(f, "it is not known which program is in front: {because}")?;
    match rules {
        0 => {}
        1 => f.write_str("; the rule for single programs is off")?,
        more => write!(f, "; the {more} rules for single programs are off")?,
    }
    if rules > 0 {
        f.write_str(&lines(places))?;
    }
    if everywhere > 0 {
        write!(
            f,
            "; {everywhere} for all programs but some apply in every program"
        )?;
    }
    Ok(())
}

fn lines(places: &[Place]) -> String {
    match (places.first(), places.last()) {
        (Some(first), Some(last)) if first == last => {
            format!(" ({}, line {})", first.file, first.line)
        }
        (Some(first), Some(last)) if first.file == last.file => {
            format!(" ({}, lines {} to {})", first.file, first.line, last.line)
        }
        (Some(first), _) => format!(" (from {}, line {})", first.file, first.line),
        _ => String::new(),
    }
}

/// For people.
pub fn sentence(
    f: &mut Formatter<'_>,
    pattern: &str,
    rules: usize,
    places: &[Place],
    because: &Reason,
) -> fmt::Result {
    let (count, are) = match rules {
        1 => ("the rule".to_owned(), "is"),
        more => (format!("the {more} rules"), "are"),
    };
    let lines = lines(places);
    write!(
        f,
        "{count} for the keyboard \"{pattern}\"{lines} {are} off: {because}"
    )
}
