//! The text of a file: whether it is TOML at all, and which line is where.

use toml_parser::lexer::TokenKind;
use toml_parser::parser::{parse_document, RecursionGuard};
use toml_parser::{Expected, ParseError, Source};

use crate::Problem;

/// Brackets in brackets; far more than a configuration has.
const DEEPEST: u32 = 80;

/// The lines of a text.
pub struct Lines<'s> {
    source: &'s str,
    /// Where each line begins.
    starts: Vec<usize>,
}

impl<'s> Lines<'s> {
    pub fn new(source: &'s str) -> Self {
        let ends = source.bytes().enumerate().filter(|(_, b)| *b == b'\n');
        let starts = std::iter::once(0).chain(ends.map(|(at, _)| at + 1));
        Self {
            source,
            starts: starts.collect(),
        }
    }

    /// The number of the line with byte `at`, counted from 1.
    pub fn at(&self, at: usize) -> u32 {
        let number = self.starts.partition_point(|&start| start <= at);
        u32::try_from(number).unwrap_or(u32::MAX)
    }

    pub fn text(&self, number: u32) -> &'s str {
        let index = number as usize;
        let start = index.checked_sub(1).and_then(|at| self.starts.get(at));
        let end = self.starts.get(index).copied();
        let end = end.unwrap_or(self.source.len());
        let line = start.and_then(|&start| self.source.get(start..end));
        line.unwrap_or_default()
    }
}

/// The first mistake in the grammar.
///
/// `toml_edit` would find it, too, but goes on building its document around it,
/// and that is where it has panicked on a missing comma. So it only gets texts
/// without a mistake.
pub fn mistake(lines: &Lines) -> Option<Problem> {
    let tokens = Source::new(lines.source).lex().into_vec();
    let mut first: Option<ParseError> = None;
    parse_document(
        &tokens,
        &mut RecursionGuard::new(&mut (), DEEPEST),
        &mut first,
    );
    let error = first?;
    let place = error.unexpected().or(error.context());
    Some(Problem {
        line: place.map_or(0, |span| {
            // An empty span: something is missing, and it belongs right after
            // what was written before.
            let before = lines.source.get(..span.start()).filter(|_| span.is_empty());
            lines.at(before.map_or(span.start(), |text| text.trim_end().len()))
        }),
        message: message(&error),
    })
}

/// What `toml_edit` found wrong at byte `at`: a text that is not one.
pub fn refused(lines: &Lines, at: Option<usize>, message: &str) -> Problem {
    let kinds = [TokenKind::MlBasicString, TokenKind::MlLiteralString];
    let mut texts = Source::new(lines.source).lex();
    // Right at the end of a text only its end can be missing. Three quotation
    // marks take in the rest of the file, so the mistake is where they are.
    let open = texts.find(|t| kinds.contains(&t.kind()) && Some(t.span().end()) == at);
    if let Some(open) = open {
        return Problem {
            line: lines.at(open.span().start()),
            message: "the text that begins here with three quotation marks never ends".into(),
        };
    }
    Problem {
        line: at.map_or(0, |at| lines.at(at)),
        message: message.to_owned(),
    }
}

fn message(error: &ParseError) -> String {
    let expected = error.expected().unwrap_or_default().iter();
    let names = expected.filter_map(|expected| match expected {
        Expected::Literal("\n") => Some("a new line".to_owned()),
        Expected::Literal(text) => Some(format!("`{text}`")),
        Expected::Description(text) => Some((*text).to_owned()),
        _ => None,
    });
    let names: Vec<String> = names.collect();
    if names.is_empty() {
        return error.description().to_owned();
    }
    format!("{}, expected {}", error.description(), names.join(", "))
}
