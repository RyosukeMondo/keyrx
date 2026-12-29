//! Files as people write them: every form the reader takes, comments in every
//! place, and nothing in its usual order.

use std::fmt::Write as _;

use proptest::prelude::*;

pub const KEYS: [&str; 6] = ["A", "S", "J", "K", "Space", "CapsLock"];
const LAYERS: [&str; 3] = ["nav", "sym", "my layer"];
pub const BOARDS: [&str; 4] = ["*usb*", "*pad", "Work Keyboard", "*"];

/// Choices for the writer: it goes round in them.
#[derive(Clone, Debug)]
pub struct Noise {
    all: Vec<u8>,
    at: usize,
    comments: usize,
}

pub fn noise() -> impl Strategy<Value = Noise> {
    prop::collection::vec(any::<u8>(), 1..150).prop_map(|all| Noise {
        all,
        at: 0,
        comments: 0,
    })
}

impl Noise {
    pub fn pick(&mut self, most: usize) -> usize {
        self.at += 1;
        // Another number each time round.
        let one = usize::from(self.all[self.at % self.all.len()]);
        (one + self.at / self.all.len() * 7) % most
    }

    fn one<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.pick(all.len())]
    }

    /// Each comment is in the file once.
    fn comment(&mut self) -> String {
        self.comments += 1;
        let more = self.one(&[
            "",
            " \"",
            " [x]",
            " = {",
            " 規則",
            " # again",
            " J = \"Down\"",
        ]);
        format!("#c{}.{more}", self.comments)
    }

    /// Lines without a setting.
    fn space(&mut self, out: &mut String) {
        for _ in 0..self.pick(4).saturating_sub(1) {
            match self.pick(3) {
                0 => out.push_str(self.one(&["\n", "  \n", "\t\n"])),
                _ => {
                    let indent = self.one(&["", "  "]);
                    let _ = writeln!(out, "{indent}{}", self.comment());
                }
            }
        }
    }

    fn end(&mut self) -> String {
        match self.pick(4) {
            0 => format!(" {}\n", self.comment()),
            1 => "  \n".into(),
            _ => "\n".into(),
        }
    }

    fn quoted(&mut self, text: &str) -> String {
        match self.pick(5) {
            0 => format!("'{text}'"),
            1 => format!("\"\"\"{text}\"\"\""),
            2 => format!("\"\\u{:04X}{}\"", text.as_bytes()[0], &text[1..]),
            _ => format!("\"{text}\""),
        }
    }

    fn number(&mut self, ms: usize) -> String {
        match self.pick(4) {
            0 => format!("0x{ms:x}"),
            1 if ms > 99 => format!("{}_{:02}", ms / 100, ms % 100),
            2 => format!("+{ms}"),
            _ => ms.to_string(),
        }
    }

    /// `[a, b]` or `{ a, b }`, in one line or several.
    fn list(&mut self, open: char, close: char, items: &[String]) -> String {
        let mut out = String::from(open);
        let many = self.pick(4) == 0;
        for (n, item) in items.iter().enumerate() {
            if many {
                out.push('\n');
                if self.pick(3) == 0 {
                    let _ = writeln!(out, "    {}", self.comment());
                }
                out.push_str("    ");
            } else {
                out.push_str(self.one(&[" ", "", "  "]));
            }
            out.push_str(item);
            if n + 1 < items.len() || self.pick(4) == 0 {
                out.push_str(self.one(&[",", " ,", ", "]));
            }
            if many && self.pick(3) == 0 {
                let _ = write!(out, " {}", self.comment());
            }
        }
        out.push_str(if many { "\n" } else { self.one(&[" ", ""]) });
        out.push(close);
        out
    }

    fn key(&mut self) -> &'static str {
        self.one(&KEYS)
    }

    fn setting(&mut self, name: &str, value: &str) -> String {
        let name = if self.pick(6) == 0 {
            format!("\"{name}\"")
        } else {
            name.to_owned()
        };
        let equals = self.one(&[" = ", "=", " =  "]);
        format!("{name}{equals}{value}")
    }

    fn layer(&mut self) -> String {
        let layer = self.one(&LAYERS);
        self.quoted(layer)
    }

    fn action(&mut self, chord: bool) -> String {
        let key = self.key();
        let quoted = self.quoted(key);
        let (time, kind) = (self.pick(400), self.pick(if chord { 6 } else { 12 }));
        let time = self.number(time);
        let mut items = match kind {
            0 | 1 => return quoted,
            2 => {
                let text = self.one(&["LCtrl+C", "LShift + LAlt", "LCtrl+LShift+T"]);
                return self.quoted(text);
            }
            3 => {
                let keys: Vec<_> = (0..self.pick(4))
                    .map(|_| format!("\"{}\"", self.key()))
                    .collect();
                let list = self.list('[', ']', &keys);
                vec![self.setting("type", &list)]
            }
            4 | 5 => {
                let name = self.one(&["layer", "toggle"]);
                let layer = self.layer();
                vec![self.setting(name, &layer)]
            }
            6 => {
                let mut items = vec![self.setting("once", "\"RShift\"")];
                if self.pick(2) == 0 {
                    items.push(self.setting("within", &time));
                }
                items
            }
            _ => {
                let layer = self.layer();
                let hold = if self.pick(2) == 0 {
                    ("hold", "\"LCtrl\"")
                } else {
                    ("hold_layer", &*layer)
                };
                let mut items = vec![self.setting(hold.0, hold.1)];
                if self.pick(4) > 0 {
                    items.push(self.setting("tap", &quoted));
                }
                if self.pick(3) == 0 {
                    let typing = self.one(&["\"decides\"", "\"ignored\"", "'other_hand'"]);
                    items.push(self.setting("typing", typing));
                }
                if self.pick(3) == 0 {
                    items.push(self.setting("pause", "150"));
                }
                items
            }
        };
        if kind > 5 && self.pick(2) == 0 {
            items.push(self.setting("after", &time));
        }
        let turn = self.pick(items.len());
        items.rotate_left(turn);
        self.list('{', '}', &items)
    }

    /// `Key = action` for a few keys.
    fn rules(&mut self, most: usize) -> Vec<String> {
        let mut seen: Vec<Vec<&str>> = Vec::new();
        let mut rules = Vec::new();
        for _ in 0..self.pick(most) {
            let mut keys = vec![self.key()];
            if self.pick(4) == 0 {
                keys.extend([self.key(), self.key()].iter().take(1 + self.at % 2));
            }
            let mut sorted = keys.clone();
            sorted.sort_unstable();
            sorted.dedup();
            if sorted.len() < keys.len() || seen.contains(&sorted) {
                continue;
            }
            seen.push(sorted);
            let title = match keys.len() {
                1 if self.pick(4) > 0 => keys[0].to_owned(),
                _ => {
                    let plus = self.one(&["+", " + "]);
                    format!("\"{}\"", keys.join(plus))
                }
            };
            let action = self.action(keys.len() > 1);
            rules.push(format!(
                "{title}{}{action}",
                self.one(&[" = ", "=", "    = "])
            ));
        }
        rules
    }

    /// A table in one of its three forms.
    fn table(
        &mut self,
        parent: &str,
        name: &str,
        rules: &[String],
        body: &mut Vec<String>,
    ) -> String {
        let mut out = String::new();
        match self.pick(5) {
            0 if !rules.is_empty() => {
                body.extend(rules.iter().map(|r| format!("{name}.{r}")));
            }
            1 => {
                let list = self.list('{', '}', rules);
                body.push(self.setting(name, &list));
            }
            _ => {
                self.space(&mut out);
                let header = self.one(&["[P.N]", "[ P . N ]", "  [P.\"N\"]"]);
                out.push_str(&header.replace('P', parent).replace('N', name));
                out.push_str(&self.end());
                let indent = self.one(&["", "", "  ", "\t"]);
                for rule in rules {
                    self.space(&mut out);
                    out.push_str(indent);
                    out.push_str(rule);
                    out.push_str(&self.end());
                }
            }
        }
        out
    }

    fn body(&mut self, out: &mut String, mut lines: Vec<String>) {
        let turn = self.pick(lines.len().max(1));
        lines.rotate_left(turn);
        for line in lines {
            self.space(out);
            out.push_str(&line);
            out.push_str(&self.end());
        }
    }

    fn asks(&mut self) -> Vec<String> {
        let mut asks = Vec::new();
        if self.pick(3) > 0 {
            let layer = self.one(&LAYERS);
            let not = self.one(&["", "", "!"]);
            asks.push(format!("layer = \"{not}{layer}\""));
        }
        if self.pick(5) == 0 {
            asks.push("ime = true".into());
        }
        if self.pick(5) == 0 {
            asks.push(
                self.one(&[
                    "language = [\"ja\"]",
                    "language = 'JA'",
                    "language = \"en-US\"",
                ])
                .into(),
            );
        }
        if asks.is_empty() || self.pick(5) == 0 {
            let names = ["\"fire*\"".to_owned(), "\"!Mail\"".to_owned()];
            let list = self.list('[', ']', &names[self.at % 2..]);
            asks.push(format!("app = {list}"));
        }
        asks
    }

    fn keyboard(&mut self, out: &mut String, board: &str) {
        self.space(out);
        out.push_str(self.one(&["[[keyboard]]", "[[ keyboard ]]", "[['keyboard']]"]));
        out.push_str(&self.end());
        let name = self.quoted(board);
        let mut body = vec![self.setting("match", &name)];
        if self.pick(3) == 0 {
            body.push(self.setting("chord_within", "60"));
        }
        if self.pick(4) == 0 {
            let is = self.one(&["true", "false"]);
            body.push(self.setting("exact_modifiers", is));
        }
        let mut hands = String::new();
        if self.pick(3) == 0 {
            let one = [format!("\"{}\"", self.key())];
            let mut lines = vec![format!(
                "left = {}",
                if self.pick(2) == 0 {
                    one[0].clone()
                } else {
                    self.list('[', ']', &one)
                }
            )];
            if self.pick(2) == 0 {
                lines.push("right = ['B' , \"Y\"]".into());
            }
            hands = self.table("keyboard", "hands", &lines, &mut body);
        }
        let mut keys = String::new();
        if self.pick(5) > 0 {
            let rules = self.rules(7);
            keys = self.table("keyboard", "keys", &rules, &mut body);
        }
        self.body(out, body);
        out.push_str(&hands);
        out.push_str(&keys);
        for _ in 0..self.pick(4) {
            self.space(out);
            out.push_str(self.one(&["[[keyboard.when]]", "[[ keyboard.'when' ]]"]));
            out.push_str(&self.end());
            let mut body = self.asks();
            let rules = self.rules(4);
            let keys = self.table("keyboard.when", "keys", &rules, &mut body);
            self.body(out, body);
            out.push_str(&keys);
        }
    }

    /// A whole file, which may say something that cannot be meant.
    pub fn file(&mut self) -> String {
        let mut out = String::new();
        self.space(&mut out);
        out.push_str("version = 1");
        out.push_str(&self.end());
        let first = self.pick(4);
        for board in &BOARDS[first..] {
            if *board == "*" || self.pick(2) == 0 {
                self.keyboard(&mut out, board);
            }
        }
        self.space(&mut out);
        if self.pick(5) == 0 {
            out.truncate(out.trim_end().len());
        }
        if self.pick(5) == 0 {
            out = out.replace('\n', "\r\n");
        }
        if self.pick(5) == 0 {
            out.insert(0, '\u{feff}');
        }
        out
    }
}
