//! Rules that cannot apply on a system that does not tell keyboards apart.

use crate::load::{Loaded, Place};
use crate::protocol::RulesOff;

/// The blocks of `loaded` that name a keyboard. `because`: what the system
/// says about it.
pub fn rules_off(loaded: &Loaded, because: &str) -> Vec<RulesOff> {
    let mut places = loaded.numbered().1.into_iter();
    let blocks = loaded.keymap.blocks.iter().map(|block| {
        let places: Vec<Place> = places
            .by_ref()
            .take(block.rules().len())
            .flatten()
            .collect();
        (block, places)
    });
    let named = blocks.filter(|(block, _)| block.pattern != "*");
    let off = named.map(|(block, places)| RulesOff {
        pattern: block.pattern.clone(),
        rules: block.rules().len(),
        places,
        because: because.to_owned(),
    });
    off.collect()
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
