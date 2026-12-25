//! Rules that cannot apply on a system that does not tell keyboards apart.

use keyrx_engine::{Block, Rule, Term};

use crate::load::{Loaded, Place};
use crate::protocol::RulesOff;

/// The rules of `loaded` for one keyboard that cannot apply. `why` says the
/// reason for a pattern, or that there is none.
pub fn rules_off(loaded: &Loaded, why: impl Fn(&str) -> Option<String>) -> Vec<RulesOff> {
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
        if let Some(because) = why(&block.pattern) {
            off.push(RulesOff {
                pattern: block.pattern.clone(),
                rules: block.rules().len(),
                places: places.into_iter().flatten().collect(),
                because,
            });
            continue;
        }
        // Rules for all keyboards that ask for one of them.
        let from = off.len();
        for (rule, place) in block.rules().iter().zip(places) {
            let first = devices(rule).into_iter().find_map(|p| Some((why(&p)?, p)));
            let Some((because, pattern)) = first else {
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
                    because,
                });
            }
        }
    }
    off
}

/// The same for people.
pub fn sentence(off: &RulesOff) -> String {
    let lines = match (off.places.first(), off.places.last()) {
        (Some(first), Some(last)) if first == last => {
            format!(" ({}, line {})", first.file, first.line)
        }
        (Some(first), Some(last)) if first.file == last.file => {
            format!(" ({}, lines {} to {})", first.file, first.line, last.line)
        }
        (Some(first), _) => format!(" (from {}, line {})", first.file, first.line),
        _ => String::new(),
    };
    let RulesOff {
        pattern,
        rules,
        because,
        ..
    } = off;
    let (count, are) = match rules {
        1 => ("the rule".to_owned(), "is"),
        more => (format!("the {more} rules"), "are"),
    };
    format!("{count} for the keyboard \"{pattern}\"{lines} {are} off: {because}")
}
