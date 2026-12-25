//! The configuration a command works with, in either form.

use std::path::Path;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use keyrx_engine::Keymap;
use keyrx_journal::Card;
use keyrx_profile::{Form, Place, Problem};

pub struct Config {
    pub keymap: Arc<Keymap>,
    pub notes: Vec<Problem>,
    /// For a script, which can be in several files: the place of each rule,
    /// whose line in `keymap` is its number. Empty for a settings file.
    places: Vec<Place>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let loaded = keyrx_profile::apart::load(path).map_err(|problems| {
            let list: Vec<_> = problems.iter().map(ToString::to_string).collect();
            anyhow!(list.join("\n"))
        })?;
        let (keymap, places) = match loaded.form {
            Form::Settings => (loaded.keymap, Vec::new()),
            Form::Script => keyrx_profile::numbered(&loaded.keymap, &loaded.places),
        };
        Ok(Self {
            keymap: Arc::new(keymap),
            notes: loaded.notes,
            places,
        })
    }

    /// Puts file and line where the explanations of a script have the numbers
    /// of rules.
    pub fn name_places(&self, cards: &mut [Card]) {
        if self.places.is_empty() {
            return;
        }
        for card in cards {
            card.because = self.named(&card.because);
            for step in &mut card.steps {
                step.text = self.named(&step.text);
            }
            let place = card.line.and_then(|number| self.place(number));
            card.line = place.map(|place| place.line);
        }
    }

    fn place(&self, number: u32) -> Option<&Place> {
        self.places.get((number as usize).checked_sub(1)?)
    }

    /// `text` with `[line 7]` or `[7行目]` as `[file:line]`.
    fn named(&self, text: &str) -> String {
        let mut parts = text.split('[');
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let cited = part.split_once(']').and_then(|(inside, rest)| {
                let number = inside.strip_prefix("line ");
                let number = number.or_else(|| inside.strip_suffix("行目"))?;
                Some((self.place(number.parse().ok()?)?, rest))
            });
            out.push('[');
            match cited {
                Some((place, rest)) => {
                    out.push_str(&place.to_string());
                    out.push(']');
                    out.push_str(rest);
                }
                None => out.push_str(part),
            }
        }
        out
    }
}
