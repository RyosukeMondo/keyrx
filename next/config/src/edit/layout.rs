//! Which part of the text says what.

use std::ops::Range;

use keyrx_engine::Term;
use toml_edit::{Item, Table, TableLike, Value};
use toml_parser::lexer::TokenKind;
use toml_parser::Source;

use crate::layers::Layers;
use crate::parse::terms_of;

pub type Span = Range<usize>;

/// The text, and the places in it that are no settings.
pub struct Text<'d> {
    pub all: &'d str,
    /// What a line ends with.
    pub newline: &'static str,
    comments: Vec<Span>,
    commas: Vec<usize>,
}

impl<'d> Text<'d> {
    pub fn new(all: &'d str) -> Self {
        let (mut comments, mut commas) = (Vec::new(), Vec::new());
        for token in Source::new(all).lex() {
            let span = token.span();
            match token.kind() {
                TokenKind::Comment => comments.push(span.start()..span.end()),
                TokenKind::Comma => commas.push(span.start()),
                _ => {}
            }
        }
        let first = all.split_inclusive('\n').next().unwrap_or_default();
        Self {
            all,
            newline: if first.ends_with("\r\n") {
                "\r\n"
            } else {
                "\n"
            },
            comments,
            commas,
        }
    }

    pub fn get(&self, span: Span) -> &'d str {
        self.all.get(span).unwrap_or_default()
    }

    pub fn line_start(&self, at: usize) -> usize {
        self.get(0..at).rfind('\n').map_or(0, |end| end + 1)
    }

    /// Behind the end of the line, where the next one begins.
    pub fn line_end(&self, at: usize) -> usize {
        let rest = self.get(at..self.all.len());
        rest.find('\n').map_or(self.all.len(), |end| at + end + 1)
    }

    /// The spaces a line begins with.
    pub fn indent(&self, at: usize) -> &'d str {
        let line = self.get(self.line_start(at)..at);
        let rest = line.trim_start_matches([' ', '\t']);
        line.get(..line.len() - rest.len()).unwrap_or_default()
    }

    pub fn comments_in(&self, span: &Span) -> impl Iterator<Item = &Span> {
        let first = self.comments.partition_point(|c| c.start < span.start);
        let all = self.comments.iter().skip(first);
        let end = span.end;
        all.take_while(move |c| c.start < end)
    }

    pub fn comma_in(&self, span: Span) -> Option<usize> {
        let first = self.commas.partition_point(|&c| c < span.start);
        self.commas.get(first).copied().filter(|c| *c < span.end)
    }

    /// A line with nothing but a comment.
    fn is_comment(&self, line: Span) -> bool {
        let text = self.get(line.clone());
        let at = line.start + (text.len() - text.trim_start().len());
        let found = self.comments.binary_search_by_key(&at, |c| c.start);
        at < line.end && found.is_ok()
    }

    fn is_blank(&self, line: Span) -> bool {
        self.get(line).trim().is_empty()
    }

    /// The start of the lines directly above the line at `start` for which `is`
    /// holds.
    fn above(&self, mut start: usize, is: impl Fn(&Self, Span) -> bool) -> usize {
        while start > 0 {
            let before = self.line_start(start - 1);
            if !is(self, before..start) {
                break;
            }
            start = before;
        }
        start
    }

    /// The lines of `span` with the comment lines directly above them, which
    /// belong to it.
    pub fn with_comments(&self, span: &Span) -> Span {
        let start = self.above(self.line_start(span.start), Self::is_comment);
        start..self.line_end(span.end)
    }

    /// The same with the empty lines above.
    pub fn with_space(&self, span: &Span) -> Span {
        let lines = self.with_comments(span);
        self.above(lines.start, Self::is_blank)..lines.end
    }

    /// Where a new section goes behind the line that ends at `end`: behind the
    /// comments directly below it, unless they belong to what follows.
    pub fn section_after(&self, end: usize) -> usize {
        let mut at = end;
        while at < self.all.len() && self.is_comment(at..self.line_end(at)) {
            at = self.line_end(at);
        }
        let follows = at < self.all.len() && !self.is_blank(at..self.line_end(at));
        if follows {
            end
        } else {
            at
        }
    }
}

/// `name = value`.
pub struct Entry<'d> {
    pub name: String,
    pub key: Span,
    pub span: Span,
    pub value: &'d Value,
}

impl Entry<'_> {
    pub fn all(&self) -> Span {
        self.key.start..self.span.end
    }
}

/// How the entries of a table are written.
#[derive(Clone)]
pub enum Home {
    /// Each in a line, below this header.
    Header(Span),
    /// Each in a line, with the name of the table in front.
    Dotted,
    /// In braces: `keys = { A = "B" }`. The name and the braces.
    Braces(Span, Span),
}

pub struct Entries<'d> {
    pub home: Home,
    pub list: Vec<Entry<'d>>,
}

pub struct WhenAt<'d> {
    pub header: Span,
    pub terms: Vec<Term>,
    pub asks: Vec<Entry<'d>>,
    pub keys: Entries<'d>,
}

pub struct BlockAt<'d> {
    pub header: Span,
    /// `match`, `chord_within` and `exact_modifiers`.
    pub settings: Vec<Entry<'d>>,
    pub hands: Option<Entries<'d>>,
    pub keys: Option<Entries<'d>>,
    pub whens: Vec<WhenAt<'d>>,
}

fn entry<'d>(table: &'d dyn TableLike, name: &str) -> Option<Entry<'d>> {
    let (key, item) = table.get_key_value(name)?;
    let value = item.as_value()?;
    Some(Entry {
        name: name.to_owned(),
        key: key.span()?,
        span: value.span()?,
        value,
    })
}

fn listed<'d>(table: &'d dyn TableLike) -> Option<Vec<Entry<'d>>> {
    table.iter().map(|(name, _)| entry(table, name)).collect()
}

fn entries<'d>(parent: &'d Table, name: &str) -> Option<Entries<'d>> {
    let (key, item) = parent.get_key_value(name)?;
    let home = match item {
        Item::Table(table) if table.is_dotted() => Home::Dotted,
        Item::Table(table) => Home::Header(table.span()?),
        Item::Value(value) => Home::Braces(key.span()?, value.span()?),
        _ => return None,
    };
    let list = listed(item.as_table_like()?)?;
    Some(Entries { home, list })
}

impl<'d> BlockAt<'d> {
    /// `None` if something has no place in the text, which a file that was read
    /// does not have.
    pub fn new(table: &'d Table, layers: &mut Layers) -> Option<Self> {
        let mut whens = Vec::new();
        let blocks = table.get("when").and_then(Item::as_array_of_tables);
        for block in blocks.into_iter().flatten() {
            let asks = block.iter().filter(|(name, _)| *name != "keys");
            let asks: Option<Vec<_>> = asks.map(|(name, _)| entry(block, name)).collect();
            whens.push(WhenAt {
                header: block.span()?,
                terms: terms_of(block, layers),
                asks: asks?,
                keys: entries(block, "keys")?,
            });
        }
        let some = |name: &str| match table.contains_key(name) {
            true => entries(table, name).map(Some),
            false => Some(None),
        };
        let settings = ["match", "chord_within", "exact_modifiers"];
        Some(Self {
            header: table.span()?,
            settings: settings.iter().filter_map(|n| entry(table, n)).collect(),
            hands: some("hands")?,
            keys: some("keys")?,
            whens,
        })
    }

    /// The end of the last line of `[[keyboard]]` itself. With `sections`, of
    /// its hands and keys, too.
    pub fn head_end(&self, text: &Text, sections: bool) -> usize {
        let mut end = self.header.end;
        for entry in &self.settings {
            end = end.max(entry.span.end);
        }
        for entries in [&self.hands, &self.keys].into_iter().flatten() {
            if sections || !matches!(entries.home, Home::Header(_)) {
                end = end.max(entries.end());
            }
        }
        text.line_end(end)
    }

    /// The end of the last line that says something.
    pub fn end(&self, text: &Text) -> usize {
        let ends = self.whens.iter().map(|w| text.line_end(w.keys.end()));
        let asks = self.whens.iter().flat_map(|w| &w.asks);
        let asks = asks.map(|a| text.line_end(a.span.end));
        let all = ends.chain(asks).max().unwrap_or(0);
        all.max(self.head_end(text, true))
    }
}

impl Entries<'_> {
    pub fn end(&self) -> usize {
        let own = match &self.home {
            Home::Header(span) | Home::Braces(_, span) => span.end,
            Home::Dotted => 0,
        };
        let list = self.list.iter().map(|e| e.span.end);
        list.max().unwrap_or(0).max(own)
    }
}
