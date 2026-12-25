//! The layers a file names, in the order it names them.

use std::collections::{HashMap, HashSet};

use keyrx_engine::LayerId;

use crate::suggest::closest;
use crate::syntax::Lines;
use crate::Problem;

#[derive(Clone, Default)]
pub struct Layer {
    pub name: String,
    /// Line of the first `when` that asks for it to be on.
    pub wanted: Option<u32>,
    pub switched: bool,
}

#[derive(Clone, Default)]
pub struct Layers {
    all: Vec<Layer>,
    known: HashMap<String, u16>,
}

impl Layers {
    pub fn known(names: &[String]) -> Self {
        let mut layers = Self::default();
        for name in names {
            layers.named(name);
        }
        layers
    }

    /// The layer called `name`, new or known.
    pub fn named(&mut self, name: &str) -> (LayerId, Option<&mut Layer>) {
        let next = u16::try_from(self.all.len()).unwrap_or(u16::MAX);
        let id = *self.known.entry(name.to_owned()).or_insert(next);
        if usize::from(id) == self.all.len() {
            self.all.push(Layer {
                name: name.to_owned(),
                ..Layer::default()
            });
        }
        (LayerId(id), self.all.get_mut(usize::from(id)))
    }

    pub fn count(&self) -> usize {
        self.all.len()
    }

    pub fn names(&self) -> Vec<String> {
        self.all.iter().map(|l| l.name.clone()).collect()
    }

    /// A layer no key switches on is almost always a misspelt name. If it is
    /// named in a line where something else is wrong already, that is the
    /// mistake to mend, not the layer.
    pub fn never_on(&self, lines: &Lines, problems: &[Problem]) -> Vec<Problem> {
        let wrong: HashSet<u32> = problems.iter().map(|p| p.line).collect();
        let quoted = wrong.iter().flat_map(|&line| lines.text(line).split('"'));
        let quoted: HashSet<&str> = quoted.collect();
        let missing = self.all.iter().filter(|l| !l.switched);
        let missing = missing.filter(|l| !quoted.contains(l.name.as_str()));
        let problem = |layer: &Layer| {
            let line = layer.wanted?;
            let switched = self.all.iter().filter(|l| l.switched);
            let near = closest(&layer.name, switched.map(|l| l.name.as_str()));
            let hint = near.map_or_else(String::new, |n| format!("; did you mean \"{n}\"?"));
            let message = format!("no key switches on layer \"{}\"{hint}", layer.name);
            Some(Problem { line, message })
        };
        missing.filter_map(problem).collect()
    }
}
