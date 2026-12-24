//! Keyboards and languages that get every rule of a configuration used.

use keyrx_engine::{Keymap, Micros, Term};

/// Possible distances between two moments: they divide 1000.
pub const GRIDS: [Micros; 5] = [4, 8, 40, 200, 1000];

/// One keyboard for every block, one for every rule that asks for a keyboard,
/// and one that may match nothing.
pub fn keyboards(keymap: &Keymap) -> Vec<Vec<String>> {
    let like = |pattern: &String| pattern.replace('*', "x");
    let mut names: Vec<Vec<String>> = Vec::new();
    for block in &keymap.blocks {
        names.push(vec![like(&block.pattern)]);
        for term in block.rules().iter().flat_map(|r| &r.when) {
            if let Term::Device(pattern) = term {
                names.push(vec![like(&block.pattern), like(pattern)]);
            }
        }
    }
    names.push(vec!["some other keyboard b".into()]);
    let mut different: Vec<Vec<String>> = Vec::new();
    for name in names {
        if !different.contains(&name) {
            different.push(name);
        }
    }
    different.truncate(1000);
    for (at, names) in different.iter_mut().enumerate() {
        names.insert(0, format!("id-{at}"));
    }
    different
}

/// Languages the rules ask for, and another one.
pub fn languages(keymap: &Keymap) -> Vec<String> {
    let rules = keymap.blocks.iter().flat_map(|b| b.rules());
    let mut all: Vec<String> = rules
        .flat_map(|r| &r.when)
        .filter_map(|term| match term {
            Term::Language(tag, _) => Some(tag.clone()),
            _ => None,
        })
        .chain(["ja".into(), "en".into()])
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}
