//! Text to keymap.

use keyrx_engine::{matches_pattern, Block, Hand, Key, Keymap, LayerId, Rule, Term};
use toml_edit::{Document, InlineTable, Item, TableLike, Value};

use crate::suggest::closest;
use crate::{action, check, Problem};

/// Reads a configuration file.
///
/// # Errors
///
/// Every problem found, in the order of the file.
pub fn parse(source: &str) -> Result<Keymap, Vec<Problem>> {
    let doc = Document::parse(source).map_err(|e| {
        vec![Problem {
            line: e.span().map_or(0, |s| line_at(source, s.start)),
            message: e.message().to_owned(),
        }]
    })?;
    let mut reader = Reader {
        source,
        layers: Vec::new(),
        problems: Vec::new(),
    };
    let blocks = reader.file(doc.as_table());
    let layers = reader.layers.iter().map(|l| l.name.clone()).collect();
    let keymap = Keymap { blocks, layers };
    reader.problems.append(&mut check(&keymap));
    reader.check_layers();
    if reader.problems.is_empty() {
        return Ok(keymap);
    }
    reader.problems.sort_by_key(|p| (p.line == 0, p.line));
    Err(reader.problems)
}

struct Layer {
    name: String,
    /// Line of the first `when` that asks for it to be on.
    wanted: Option<u32>,
    switched: bool,
}

struct Reader<'s> {
    source: &'s str,
    layers: Vec<Layer>,
    problems: Vec<Problem>,
}

fn line_at(source: &str, at: usize) -> u32 {
    let before = source.as_bytes().get(..at).unwrap_or_default();
    let newlines = before.iter().filter(|&&b| b == b'\n').count();
    u32::try_from(newlines + 1).unwrap_or(u32::MAX)
}

/// The layer called `name`, new or known.
fn intern(layers: &mut Vec<Layer>, name: &str) -> usize {
    layers
        .iter()
        .position(|l| l.name == name)
        .unwrap_or_else(|| {
            layers.push(Layer {
                name: name.to_owned(),
                wanted: None,
                switched: false,
            });
            layers.len() - 1
        })
}

fn layer_id(index: usize) -> LayerId {
    LayerId(u16::try_from(index).unwrap_or(u16::MAX))
}

/// The settings of `[keyboard.hands]`.
pub const HANDS: [(&str, Hand); 3] = [
    ("left", Hand::Left),
    ("right", Hand::Right),
    ("either", Hand::Either),
];

/// The conditions of `[[keyboard.when]]`.
const ASKS: [&str; 5] = ["layer", "device", "ime", "language", "app"];

/// `ja` or `en-US`: what the operating systems report, not `Japanese`.
#[must_use]
pub fn is_language(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let first = parts.next().unwrap_or_default();
    let letters = first.bytes().all(|b| b.is_ascii_alphabetic());
    let rest = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric());
    letters && (2..=3).contains(&first.len()) && parts.all(rest)
}

/// `Space.tap = "A"` instead of `Space = { tap = "A" }`.
fn is_dotted(value: &Value) -> bool {
    value.as_inline_table().is_some_and(InlineTable::is_dotted)
}

impl Reader<'_> {
    fn problem(&mut self, line: u32, message: impl Into<String>) {
        let message = message.into();
        self.problems.push(Problem { line, message });
    }

    fn line_of(&self, table: &dyn TableLike, name: &str) -> u32 {
        table
            .get_key_value(name)
            .and_then(|(key, item)| key.span().or_else(|| item.span()))
            .map_or(0, |span| line_at(self.source, span.start))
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
            let line = table.span().map_or(0, |s| line_at(self.source, s.start));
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
        self.only(table, &["match", "chord_within", "hands", "keys", "when"]);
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
                    self.only(block, &[&ASKS[..], &["keys"]].concat());
                    let terms = self.terms(block);
                    if !block.contains_key("keys") {
                        let line = block.span().map_or(0, |s| line_at(self.source, s.start));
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
        let block = Block::new(pattern.to_owned(), rules).with_hands(hands);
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
            let layers = &mut self.layers;
            let mut switch = |name: &str| {
                let at = intern(layers, name);
                if let Some(layer) = layers.get_mut(at) {
                    layer.switched = true;
                }
                layer_id(at)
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
        }
    }

    fn terms(&mut self, block: &dyn TableLike) -> Vec<Term> {
        let mut terms = Vec::new();
        for name in self.names(block, "layer") {
            let line = self.line_of(block, "layer");
            let (name, on) = match name.strip_prefix('!') {
                Some(name) => (name, false),
                None => (name.as_str(), true),
            };
            if let Err(message) = action::layer_name(name) {
                self.problem(line, message);
                continue;
            }
            let at = intern(&mut self.layers, name);
            if let Some(layer) = self.layers.get_mut(at).filter(|_| on) {
                layer.wanted.get_or_insert(line);
            }
            terms.push(Term::Layer(layer_id(at), on));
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
        for tag in self.names(block, "language") {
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
        let devices = self.names(block, "device");
        if devices.len() > 1 {
            let line = self.line_of(block, "device");
            let text = "\"device\" takes one name; write one [[keyboard.when]] for each keyboard";
            self.problem(line, text);
        }
        terms.extend(devices.into_iter().map(Term::Device));
        self.apps(block, &mut terms);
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
        for name in self.names(block, "app") {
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

    /// A name or a list of names.
    fn names(&mut self, table: &dyn TableLike, setting: &str) -> Vec<String> {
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

    /// Whether the layer is named where something else is wrong already: then
    /// that is the mistake to mend, not the layer.
    fn wrong_line_names(&self, layer: &str) -> bool {
        let quoted = format!("\"{layer}\"");
        let line = |p: &Problem| self.source.lines().nth((p.line as usize).checked_sub(1)?);
        let mut wrong = self.problems.iter().filter_map(line);
        wrong.any(|text| text.contains(&quoted))
    }

    /// A layer no key switches on is almost always a misspelt name.
    fn check_layers(&mut self) {
        let switched = |l: &&Layer| l.switched;
        let mut problems = Vec::new();
        for layer in self.layers.iter().filter(|l| !l.switched) {
            let Some(line) = layer.wanted else { continue };
            if self.wrong_line_names(&layer.name) {
                continue;
            }
            let others = self.layers.iter().filter(switched);
            let near = closest(&layer.name, others.map(|l| l.name.as_str()));
            let hint = near.map_or_else(String::new, |n| format!("; did you mean \"{n}\"?"));
            let message = format!("no key switches on layer \"{}\"{hint}", layer.name);
            problems.push(Problem { line, message });
        }
        self.problems.append(&mut problems);
    }
}
