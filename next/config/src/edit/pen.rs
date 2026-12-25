//! Takes out and puts in pieces of the text of one keyboard.

use std::ops::Range;

use keyrx_engine::{Key, Term};

use super::layout::{Entries, Entry, Home, Span, Text};

pub type Case = (Vec<Key>, Vec<Term>);

/// A comment that goes: where it is, and the rule it belongs to.
pub struct Gone {
    pub at: Span,
    pub rule: Option<Case>,
}

/// What comes first of several things put in at one place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Belongs to what is above.
    Entry,
    /// The hands or keys of the keyboard.
    Table,
    When,
}

pub struct Pen<'t, 'd> {
    pub text: &'t Text<'d>,
    pieces: Vec<(Span, Kind, String)>,
    pub gone: Vec<Gone>,
}

impl<'t, 'd> Pen<'t, 'd> {
    pub fn new(text: &'t Text<'d>) -> Self {
        Self {
            text,
            pieces: Vec::new(),
            gone: Vec::new(),
        }
    }

    /// Writes `new` instead of `span`. Comments in it are gone.
    pub fn replace(&mut self, span: Span, new: String, rule: Option<&Case>) {
        let comments = self.text.comments_in(&span).cloned();
        self.gone.extend(comments.map(|at| Gone {
            at,
            rule: rule.cloned(),
        }));
        self.pieces.push((span, Kind::Entry, new));
    }

    pub fn remove(&mut self, span: Span, rule: Option<&Case>) {
        self.replace(span, String::new(), rule);
    }

    fn insert(&mut self, at: usize, new: String) {
        self.pieces.push((at..at, Kind::Entry, new));
    }

    /// Puts whole lines at the beginning of a line, or at the end of the file.
    pub fn insert_lines(&mut self, at: usize, kind: Kind, lines: &str) {
        let newline = self.text.newline;
        let before = self.text.get(0..at);
        let first = !before.is_empty() && !before.ends_with('\n');
        let lines = lines.replace('\n', newline);
        let start = if first { newline } else { "" };
        self.pieces.push((at..at, kind, format!("{start}{lines}")));
    }

    /// Puts `name = value` behind the other entries.
    pub fn add_entries(&mut self, entries: &Entries, new: &[(String, String)], goes: &[usize]) {
        if new.is_empty() {
            return;
        }
        let like = entries.list.last();
        let line = |front: &str| -> String {
            let lines = new.iter().map(|(n, v)| format!("{front}{n} = {v}\n"));
            lines.collect()
        };
        match &entries.home {
            Home::Header(header) => {
                let front = self.text.indent(like.map_or(header.start, |e| e.key.start));
                let end = like.map_or(header.end, |e| e.span.end);
                self.insert_lines(self.text.line_end(end), Kind::Entry, &line(front));
            }
            Home::Dotted => {
                // The lines are where they are, whatever their order.
                let last = entries.list.iter().max_by_key(|e| e.key.start);
                let Some(last) = last else { return };
                let start = self.text.line_start(last.key.start);
                let front = self.text.get(start..last.key.start);
                self.insert_lines(self.text.line_end(last.span.end), Kind::Entry, &line(front));
            }
            Home::Braces(_, braces) => {
                let items: Vec<Span> = entries.list.iter().map(Entry::all).collect();
                let new: Vec<_> = new.iter().map(|(n, v)| format!("{n} = {v}")).collect();
                self.add_items(braces, &items, goes, &new);
            }
        }
    }

    /// Puts items behind the last one that stays.
    pub fn add_items(&mut self, braces: &Span, items: &[Span], goes: &[usize], new: &[String]) {
        if new.is_empty() {
            return;
        }
        let new = new.join(", ");
        let last = (0..items.len()).rev().find(|n| !goes.contains(n));
        match last.and_then(|n| items.get(n)) {
            Some(last) => self.insert(last.end, format!(", {new}")),
            None => self.insert(braces.start + 1, format!(" {new}")),
        }
    }

    /// Takes the items with the numbers `goes` out of braces or brackets, each
    /// with one comma. Comments between the items stay.
    pub fn remove_items(
        &mut self,
        braces: &Span,
        items: &[Span],
        goes: &[usize],
        case: impl Fn(usize) -> Option<Case>,
    ) {
        let text = self.text;
        let comma_after = |n: usize| {
            let end = items.get(n)?.end;
            let next = items.get(n + 1).map_or(braces.end, |i| i.start);
            text.comma_in(end..next)
        };
        let spaces = |at: usize| {
            let rest = text.get(at..braces.end);
            at + (rest.len() - rest.trim_start_matches([' ', '\t']).len())
        };
        for &n in goes {
            let Some(item) = items.get(n) else { continue };
            self.remove(item.clone(), case(n).as_ref());
            if let Some(comma) = comma_after(n) {
                self.blank(item.end..comma);
                self.remove(comma..spaces(comma + 1), None);
            }
        }
        // Without a comma behind the last item, one is left before it.
        let last = items.len().checked_sub(1);
        if last.is_some_and(|n| goes.contains(&n) && comma_after(n).is_none()) {
            let stays = (0..items.len()).rev().find(|n| !goes.contains(n));
            let comma = stays.and_then(comma_after);
            if let Some(comma) = comma {
                self.remove(comma..spaces(comma + 1), None);
            }
        }
    }

    /// Takes away spaces, if there is nothing else.
    fn blank(&mut self, span: Range<usize>) {
        if !span.is_empty() && self.text.get(span.clone()).trim().is_empty() {
            self.remove(span, None);
        }
    }

    /// The text of `span` with everything done. `None` if two pieces are in
    /// each other's way.
    pub fn finish(mut self, span: Span) -> Option<(String, Vec<Gone>)> {
        self.pieces
            .sort_by_key(|(at, kind, _)| (at.start, at.end, *kind));
        let mut out = String::new();
        let mut at = span.start;
        for (piece, _, new) in &self.pieces {
            if piece.start < at || piece.end > span.end {
                return None;
            }
            out.push_str(self.text.get(at..piece.start));
            out.push_str(new);
            at = piece.end;
        }
        out.push_str(self.text.get(at..span.end));
        Some((out, self.gone))
    }
}
