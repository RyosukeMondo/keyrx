//! Text to keymap.

use keyrx_engine::{matches_pattern, Block, Hand, Key, Keymap, Rule, Term};
use toml_edit::{Document, InlineTable, Item, TableLike, Value};

use crate::conditions::ASKS;
use crate::layers::Layers;
use crate::limits::{MOST_KEYBOARDS, MOST_LAYERS, MOST_RULES};
use crate::suggest::closest;
use crate::syntax::{mistake, refused, Lines};
use crate::{action, check, Problem};

/// Reads a configuration file.
///
/// # Errors
///
/// Every problem found, in the order of the file.
pub fn parse(source: &str) -> Result<Keymap, Vec<Problem>> {
    let lines = Lines::new(source);
    if let Some(problem) = mistake(&lines) {
        return Err(vec![problem]);
    }
    let doc = Document::parse(source).map_err(|e| {
        let at = e.span().map(|s| s.start);
        vec![refused(&lines, at, e.message())]
    })?;
    let mut reader = Reader {
        lines,
        layers: Layers::default(),
        problems: Vec::new(),
        rules: 0,
        full: false,
    };
    let blocks = reader.file(doc.as_table());
    let layers = reader.layers.names();
    let keymap = Keymap { blocks, layers };
    if !reader.full {
        // What is not read would be missed everywhere.
        reader.problems.append(&mut check(&keymap));
        let never_on = reader.layers.never_on(&reader.lines, &reader.problems);
        reader.problems.extend(never_on);
    }
    if reader.problems.is_empty() {
        return Ok(keymap);
    }
    reader.problems.sort_by_key(|p| (p.line == 0, p.line));
    Err(reader.problems)
}

pub struct Reader<'s> {
    lines: Lines<'s>,
    pub layers: Layers,
    problems: Vec<Problem>,
    /// Rules and blocks of conditions so far.
    rules: usize,
    /// A limit was reached; the rest of the file is not read.
    full: bool,
}

/// The settings of `[keyboard.hands]`.
pub const HANDS: [(&str, Hand); 3] = [
    ("left", Hand::Left),
    ("right", Hand::Right),
    ("either", Hand::Either),
];

/// `Space.tap = "A"` instead of `Space = { tap = "A" }`.
fn is_dotted(value: &Value) -> bool {
    value.as_inline_table().is_some_and(InlineTable::is_dotted)
}

/// The conditions of a `[[keyboard.when]]` in a file that was read before.
pub fn terms_of(block: &dyn TableLike, layers: &mut Layers) -> Vec<Term> {
    let mut reader = Reader {
        lines: Lines::new(""),
        layers: std::mem::take(layers),
        problems: Vec::new(),
        rules: 0,
        full: false,
    };
    let terms = reader.terms(block);
    *layers = reader.layers;
    terms
}

impl Reader<'_> {
    pub fn problem(&mut self, line: u32, message: impl Into<String>) {
        let message = message.into();
        self.problems.push(Problem { line, message });
    }

    /// Whether `count` is within `most`. If not, that is said once, and the
    /// rest of the file is not read.
    fn room(&mut self, count: usize, most: usize, line: u32, what: &str) -> bool {
        if count > most && !self.full {
            self.full = true;
            let text = format!("a file has at most {most} {what}; the rest is not read");
            self.problem(line, text);
        }
        !self.full
    }

    pub fn line_of(&self, table: &dyn TableLike, name: &str) -> u32 {
        table
            .get_key_value(name)
            .and_then(|(key, item)| key.span().or_else(|| item.span()))
            .map_or(0, |span| self.lines.at(span.start))
    }

    fn only(&mut self, table: &dyn TableLike, allowed: &[&str]) {
        for (name, _) in table.iter() {
            if !allowed.contains(&name) {
                let near = closest(name, allowed.iter().copied());
                let hint = near.map_or_else(
                    || format!("; expected {}", allowed.join(", ")),
                    |near| format!("; did you mean \"{near}\"?"),
                );
                let line = self.line_of(table, name);
                self.problem(line, format!("unknown setting \"{name}\"{hint}"));
            }
        }
    }

    fn file(&mut self, root: &dyn TableLike) -> Vec<Block> {
        self.only(root, &["version", "keyboard"]);
        if root.get("version").and_then(Item::as_integer) != Some(1) {
            let line = self.line_of(root, "version").max(1);
            self.problem(line, "the file must say version = 1");
        }
        let keyboards = root.get("keyboard");
        let Some(keyboards) = keyboards.and_then(Item::as_array_of_tables) else {
            if keyboards.is_some() {
                let line = self.line_of(root, "keyboard");
                self.problem(line, "write [[keyboard]] with two brackets on each side");
            } else {
                self.problem(0, "there is no [[keyboard]]");
            }
            return Vec::new();
        };
        let mut blocks: Vec<(u32, Block)> = Vec::new();
        for table in keyboards {
            let line = table.span().map_or(0, |s| self.lines.at(s.start));
            if !self.room(blocks.len() + 1, MOST_KEYBOARDS, line, "[[keyboard]]") {
                break;
            }
            let block = self.keyboard(table);
            let takes = |(_, b): &&(u32, Block)| matches_pattern(&block.pattern, &b.pattern);
            if let Some((first, _)) = blocks.iter().find(takes) {
                let text = format!(
                    "this [[keyboard]] is never used: the one in line {first} takes the same \
                     keyboards; put the narrower name first"
                );
                self.problem(line, text);
            }
            blocks.push((line, block));
        }
        blocks.into_iter().map(|(_, block)| block).collect()
    }

    fn keyboard(&mut self, table: &toml_edit::Table) -> Block {
        self.only(
            table,
            &[
                "match",
                "chord_within",
                "exact_modifiers",
                "hands",
                "keys",
                "when",
            ],
        );
        let pattern = match table.get("match").map(Item::as_str) {
            None => "*",
            Some(Some(pattern)) if !pattern.is_empty() => pattern,
            Some(_) => {
                let line = self.line_of(table, "match");
                self.problem(line, "\"match\" takes a keyboard name in quotes");
                "*"
            }
        };
        let mut rules = Vec::new();
        self.keys(table, &[], &mut rules);
        if let Some(when) = table.get("when") {
            if let Some(blocks) = when.as_array_of_tables() {
                for block in blocks {
                    let line = block.span().map_or(0, |s| self.lines.at(s.start));
                    if !self.count_rule(line) {
                        break;
                    }
                    self.only(block, &[&ASKS[..], &["keys"]].concat());
                    let terms = self.terms(block);
                    if !block.contains_key("keys") {
                        let text = "this [[keyboard.when]] has no [keyboard.when.keys]";
                        self.problem(line, text);
                    }
                    self.keys(block, &terms, &mut rules);
                }
            } else {
                let line = self.line_of(table, "when");
                self.problem(line, "write conditions as [[keyboard.when]]");
            }
        }
        let hands = self.hands(table);
        let exact = table.get("exact_modifiers").map(Item::as_bool);
        if exact == Some(None) {
            let line = self.line_of(table, "exact_modifiers");
            self.problem(line, "\"exact_modifiers\" is true or false");
        }
        let block = Block::new(pattern.to_owned(), rules)
            .with_hands(hands)
            .with_exact_modifiers(exact.flatten() == Some(true));
        match table.get("chord_within").map(Item::as_value) {
            None => block,
            Some(value) => match value.map_or(Err(()), |v| action::whole_millis(v).ok_or(())) {
                Ok(time) => block.with_chord_time(time),
                Err(()) => {
                    let line = self.line_of(table, "chord_within");
                    self.problem(line, action::takes_millis("chord_within"));
                    block
                }
            },
        }
    }

    /// `[keyboard.hands]`: keys that are not typed with the usual hand.
    fn hands(&mut self, keyboard: &dyn TableLike) -> Vec<(Key, Hand)> {
        let Some(item) = keyboard.get("hands") else {
            return Vec::new();
        };
        let Some(table) = item.as_table_like() else {
            let line = self.line_of(keyboard, "hands");
            self.problem(line, "\"hands\" is a table: left = [\"B\"], right, either");
            return Vec::new();
        };
        self.only(table, &HANDS.map(|(setting, _)| setting));
        let mut hands: Vec<(Key, Hand)> = Vec::new();
        for (setting, hand) in HANDS {
            for name in self.names(table, setting) {
                let line = self.line_of(table, setting);
                match action::key(&name) {
                    Ok(key) if hands.iter().any(|(k, _)| *k == key) => {
                        self.problem(line, format!("{name} is given a hand twice"));
                    }
                    Ok(key) => hands.push((key, hand)),
                    Err(message) => self.problem(line, message),
                }
            }
        }
        hands
    }

    fn keys(&mut self, parent: &dyn TableLike, when: &[Term], rules: &mut Vec<Rule>) {
        let Some(item) = parent.get("keys") else {
            return;
        };
        let Some(keys) = item.as_table_like() else {
            let line = self.line_of(parent, "keys");
            self.problem(line, "\"keys\" is a table of Key = action");
            return;
        };
        for (name, item) in keys.iter() {
            let line = self.line_of(keys, name);
            if !self.count_rule(line) {
                return;
            }
            let layers = &mut self.layers;
            let mut switch = |name: &str| {
                let (id, layer) = layers.named(name);
                if let Some(layer) = layer {
                    layer.switched = true;
                }
                id
            };
            let rule = action::keys(name).and_then(|(key, with)| {
                let form = || format!("write it in one line: {name} = {{ ... }}");
                let value = item.as_value().filter(|v| !is_dotted(v)).ok_or_else(form)?;
                Ok(Rule {
                    key,
                    with,
                    when: when.to_vec(),
                    action: action::read(value, &mut switch)?,
                    line,
                })
            });
            match rule {
                Ok(rule) => rules.push(rule),
                Err(message) => self.problem(line, message),
            }
            self.count_layers(line);
        }
    }

    fn count_rule(&mut self, line: u32) -> bool {
        self.rules += 1;
        self.room(self.rules, MOST_RULES, line, "rules and conditions")
    }

    pub fn count_layers(&mut self, line: u32) {
        self.room(self.layers.count(), MOST_LAYERS, line, "layers");
    }

    /// A name or a list of names.
    pub fn names(&mut self, table: &dyn TableLike, setting: &str) -> Vec<String> {
        let names = match table.get(setting).map(Item::as_value) {
            None => return Vec::new(),
            Some(Some(Value::String(name))) => Some(vec![name.value().clone()]),
            Some(Some(Value::Array(list))) => {
                let names = list.iter().map(|v| v.as_str().map(str::to_owned));
                names.collect()
            }
            Some(_) => None,
        };
        let whole = |names: &Vec<String>| !names.is_empty() && names.iter().all(|n| !n.is_empty());
        names.filter(whole).unwrap_or_else(|| {
            let line = self.line_of(table, setting);
            self.problem(
                line,
                format!("\"{setting}\" takes a name or a list of names"),
            );
            Vec::new()
        })
    }
}
