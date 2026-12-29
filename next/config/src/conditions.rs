//! The conditions of `[[keyboard.when]]`.

use keyrx_engine::{Modifier, Term};
use toml_edit::{Item, TableLike};

use crate::action;
use crate::limits::MOST_NAMES;
use crate::parse::Reader;

/// Every condition.
pub const ASKS: [&str; 6] = ["layer", "device", "ime", "language", "app", "held"];

/// `ja` or `en-US`: what the operating systems report, not `Japanese`.
#[must_use]
pub fn is_language(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let first = parts.next().unwrap_or_default();
    let letters = first.bytes().all(|b| b.is_ascii_alphabetic());
    let rest = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric());
    letters && (2..=3).contains(&first.len()) && parts.all(rest)
}

impl Reader<'_> {
    pub fn terms(&mut self, block: &dyn TableLike) -> Vec<Term> {
        let mut terms = Vec::new();
        for name in self.asked(block, "layer") {
            let line = self.line_of(block, "layer");
            let (name, on) = match name.strip_prefix('!') {
                Some(name) => (name, false),
                None => (name.as_str(), true),
            };
            if let Err(message) = action::layer_name(name) {
                self.problem(line, message);
                continue;
            }
            let (id, layer) = self.layers.named(name);
            if let Some(layer) = layer.filter(|_| on) {
                layer.wanted.get_or_insert(line);
            }
            terms.push(Term::Layer(id, on));
            self.count_layers(line);
        }
        if let Some(ime) = block.get("ime") {
            match ime.as_bool() {
                Some(on) => terms.push(Term::Ime(on)),
                None => {
                    let line = self.line_of(block, "ime");
                    self.problem(line, "\"ime\" is true or false");
                }
            }
        }
        for tag in self.asked(block, "language") {
            if !is_language(tag.strip_prefix('!').unwrap_or(&tag)) {
                let line = self.line_of(block, "language");
                let text = format!("\"{tag}\" is not a language tag such as \"ja\" or \"en-US\"");
                self.problem(line, text);
            }
            terms.push(match tag.strip_prefix('!') {
                Some(tag) => Term::Language(tag.to_owned(), false),
                None => Term::Language(tag, true),
            });
        }
        let devices = self.asked(block, "device");
        if devices.len() > 1 {
            let line = self.line_of(block, "device");
            let text = "\"device\" takes one name; write one [[keyboard.when]] for each keyboard";
            self.problem(line, text);
        }
        terms.extend(devices.into_iter().map(Term::Device));
        self.apps(block, &mut terms);
        self.held(block, &mut terms);
        if !ASKS.iter().any(|setting| block.contains_key(setting)) && block.contains_key("keys") {
            let line = self.line_of(block, "keys");
            self.problem(
                line,
                "[[keyboard.when]] needs a condition, e.g. layer = \"nav\"",
            );
        }
        terms
    }

    /// `["firefox*", "!*private*"]`: one of those without `!`, and none of
    /// those with it.
    fn apps(&mut self, block: &dyn TableLike, terms: &mut Vec<Term>) {
        let (mut wanted, mut others) = (Vec::new(), Vec::new());
        for name in self.asked(block, "app") {
            match name.strip_prefix('!') {
                None => wanted.push(name),
                Some("") => {
                    let line = self.line_of(block, "app");
                    self.problem(line, "\"!\" needs the name of an application after it");
                }
                Some(name) => others.push(name.to_owned()),
            }
        }
        for (names, is) in [(wanted, true), (others, false)] {
            if !names.is_empty() {
                terms.push(Term::App(names, is));
            }
        }
    }

    /// `["Ctrl", "!Shift"]`: Ctrl is held and Shift is not.
    fn held(&mut self, block: &dyn TableLike, terms: &mut Vec<Term>) {
        for name in self.asked(block, "held") {
            let (wanted, is) = match name.strip_prefix('!') {
                Some(name) => (name, false),
                None => (name.as_str(), true),
            };
            let mut all = Modifier::NAMES.iter();
            if let Some((modifier, _)) = all.find(|(_, n)| *n == wanted) {
                terms.push(Term::Held(*modifier, is));
            } else {
                let line = self.line_of(block, "held");
                let text = "\"held\" takes Shift, Ctrl, Alt or Meta, or \"!Shift\" for not held";
                self.problem(line, text);
            }
        }
    }

    /// The names of a condition.
    fn asked(&mut self, block: &dyn TableLike, setting: &str) -> Vec<String> {
        let names = self.names(block, setting);
        if names.len() <= MOST_NAMES {
            return names;
        }
        let line = self.line_of(block, setting);
        self.problem(
            line,
            format!("\"{setting}\" takes at most {MOST_NAMES} names"),
        );
        Vec::new()
    }
}
