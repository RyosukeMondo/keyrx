//! Changes in the text of a file: only the lines concerned change.

mod block;
mod layout;
mod pen;
mod places;
mod rules;

use std::collections::{BTreeMap, BTreeSet};

use keyrx_engine::{Key, Keymap, LayerId, Term};
use toml_edit::{Document, Item, Table};

use self::block::{Editor, Sides};
use self::layout::{BlockAt, Text};
use self::pen::{Gone, Pen};
use crate::change::{keys_of, when_of, Draft, When};
use crate::layers::Layers;
use crate::syntax::Lines;
use crate::write::write_block;
use crate::{apply, changes, parse, Change, Changes, Problem, Unfit, WriteError};

/// A file with changes made in it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Edited {
    pub text: String,
    /// Every comment that is gone, in the order of the old file.
    pub removed: Vec<Removed>,
    /// The layers that `removed` speaks of.
    pub layers: Vec<String>,
}

/// A comment that went with what it belonged to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Removed {
    /// Its line in the old file.
    pub line: u32,
    /// With its `#`.
    pub text: String,
    pub keyboard: String,
    /// The rule it belonged to; `None` if to a keyboard or to conditions.
    pub rule: Option<(Vec<Key>, Vec<Term>)>,
}

/// Why nothing was changed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EditError {
    /// The file cannot be read as it is.
    NotRead(Vec<Problem>),
    /// The file says something else than the changes began with: rebase them.
    Unfit(Unfit),
    /// A file has no words for it.
    CannotSay(WriteError),
    /// The file could not be read afterwards; the lines are those it would have.
    WouldNotRead(Vec<Problem>),
    /// It cannot be done without writing other lines again.
    NotInPlace(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let first = |problems: &[Problem]| problems.first().map(ToString::to_string);
        match self {
            Self::NotRead(problems) => {
                let first = first(problems).unwrap_or_default();
                write!(f, "the file cannot be read: {first}")
            }
            Self::Unfit(unfit) => unfit.fmt(f),
            Self::CannotSay(error) => error.fmt(f),
            Self::WouldNotRead(problems) => {
                let first = first(problems).unwrap_or_default();
                write!(f, "the file could not be read afterwards: {first}")
            }
            Self::NotInPlace(why) => write!(f, "this cannot be changed in place: {why}"),
        }
    }
}

impl std::error::Error for EditError {}

/// Makes `changes` in `text`. Everything else stays as it is, to the byte.
///
/// A comment belongs to what is in the same line or directly below it, and goes
/// with it. If the last rule under some conditions goes, the conditions go, too.
///
/// # Errors
///
/// When that is not possible. The file is never written anew instead.
pub fn edit(text: &str, wanted: &Changes) -> Result<Edited, EditError> {
    let read = parse(text).map_err(EditError::NotRead)?;
    let goal = apply(wanted, &read).map_err(EditError::Unfit)?;
    let net = changes(&read, &goal);
    let layers = Layers::known(&goal.layers);
    if net.list.is_empty() {
        return Ok(Edited {
            text: text.to_owned(),
            removed: Vec::new(),
            layers: layers.names(),
        });
    }
    let whole = Whole {
        text: Text::new(text),
        from: Draft::new(&read, layers.clone()),
        to: Draft::new(&goal, layers),
        read: &read,
        goal: &goal,
        moved: moved(&net),
    };
    let doc = Document::parse(text).map_err(|e| EditError::NotInPlace(e.message().to_owned()))?;
    let edited = whole.edit(doc.as_table())?;
    let again = parse(&edited.text).map_err(EditError::WouldNotRead)?;
    if changes(&again, &goal).list.is_empty() {
        return Ok(edited);
    }
    let text = "the file would say something else than was asked for".to_owned();
    Err(EditError::NotInPlace(text))
}

type Ids = BTreeSet<(Vec<Key>, When)>;

/// Of each keyboard, the rules that get another place among those for the same
/// keys. The layers are those of the goal, which begin with those of the text.
fn moved(net: &Changes) -> BTreeMap<String, Ids> {
    let mut moved: BTreeMap<String, Ids> = BTreeMap::new();
    for change in &net.list {
        if let Change::Rule {
            at,
            was: Some(was),
            now: Some(now),
        } = change
        {
            if was.before != now.before {
                let id = (keys_of(at.keys.iter().copied()), when_of(&at.when));
                moved.entry(at.keyboard.clone()).or_default().insert(id);
            }
        }
    }
    moved
}

struct Whole<'t> {
    text: Text<'t>,
    read: &'t Keymap,
    goal: &'t Keymap,
    from: Draft,
    to: Draft,
    moved: BTreeMap<String, Ids>,
}

/// The text of one keyboard, with the empty lines and comments above it.
struct Piece {
    pattern: String,
    text: String,
}

impl Whole<'_> {
    fn edit(&self, root: &Table) -> Result<Edited, EditError> {
        let odd = || EditError::NotInPlace("a part of the file was not found".into());
        let mut layers = Layers::known(&self.goal.layers);
        let tables = root.get("keyboard").and_then(Item::as_array_of_tables);
        let tables = tables.into_iter().flatten();
        let blocks: Option<Vec<BlockAt>> = tables.map(|t| BlockAt::new(t, &mut layers)).collect();
        let blocks = blocks.filter(|b| b.len() == self.read.blocks.len());
        let blocks = blocks.ok_or_else(odd)?;
        let start = |b: &BlockAt| self.text.with_space(&b.header).start;
        let mut out = Piece {
            pattern: String::new(),
            text: self.text.get(0..blocks.first().map_or(0, start)).to_owned(),
        };
        let (mut pieces, mut gone): (Vec<Piece>, Vec<(String, Gone)>) = (Vec::new(), Vec::new());
        let on = rules::switched(self.goal.blocks.iter().flat_map(|b| b.rules()));
        for (n, at) in blocks.iter().enumerate() {
            let end = blocks.get(n + 1).map_or(self.text.all.len(), start);
            let span = start(at)..end;
            let pattern = self.read.blocks.get(n).map(|b| b.pattern.clone());
            let pattern = pattern.ok_or_else(odd)?;
            let pen = self.keyboard(n, &pattern, at, &on)?;
            let (text, comments) = match pen {
                Some(pen) => pen.finish(span).ok_or_else(odd)?,
                None => {
                    // All it says goes; comments below that stay.
                    let mut pen = Pen::new(&self.text);
                    pen.remove(span.start..at.end(&self.text), None);
                    let (rest, comments) = pen.finish(span).ok_or_else(odd)?;
                    gone.extend(comments.into_iter().map(|c| (pattern.clone(), c)));
                    let before = pieces.last_mut().unwrap_or(&mut out);
                    before.text.push_str(&rest);
                    continue;
                }
            };
            gone.extend(comments.into_iter().map(|c| (pattern.clone(), c)));
            pieces.push(Piece { pattern, text });
        }
        self.join(&mut out.text, &pieces)?;
        Ok(self.edited(out.text, gone))
    }

    /// The changed text of the keyboard with the number `n`; `None` if it goes.
    fn keyboard<'t>(
        &'t self,
        n: usize,
        pattern: &str,
        at: &BlockAt<'t>,
        on: &BTreeSet<LayerId>,
    ) -> Result<Option<Pen<'t, 't>>, EditError> {
        let none = Ids::new();
        let sides = (self.read.blocks.get(n), self.from.block(pattern));
        let ((Some(read), Some(from)), Some(to)) = (sides, self.to.block(pattern)) else {
            return Ok(None);
        };
        let mut editor = Editor {
            pen: Pen::new(&self.text),
            at,
            sides: Sides {
                read,
                from,
                to,
                moved: self.moved.get(pattern).unwrap_or(&none),
                keymap: self.goal,
            },
        };
        editor.chord_time().map_err(EditError::CannotSay)?;
        editor.exact_modifiers();
        editor.hands().map_err(EditError::CannotSay)?;
        rules::change_rules(&mut editor, on)?;
        Ok(Some(editor.pen))
    }

    /// Puts the keyboards behind `out` in their order, with the new ones.
    fn join(&self, out: &mut String, pieces: &[Piece]) -> Result<(), EditError> {
        let newline = self.text.newline;
        for block in &self.goal.blocks {
            let old = pieces.iter().find(|p| p.pattern == block.pattern);
            if !out.is_empty() && !out.ends_with('\n') {
                out.push_str(newline);
            }
            if let Some(old) = old {
                out.push_str(&old.text);
            } else {
                let mut new = String::new();
                write_block(&mut new, self.goal, block).map_err(EditError::CannotSay)?;
                out.push_str(&new.replace('\n', newline));
            }
        }
        Ok(())
    }

    fn edited(&self, text: String, mut gone: Vec<(String, Gone)>) -> Edited {
        gone.sort_by_key(|(_, gone)| gone.at.start);
        let lines = Lines::new(self.text.all);
        let removed = gone.into_iter().map(|(keyboard, gone)| Removed {
            line: lines.at(gone.at.start),
            text: self.text.get(gone.at).to_owned(),
            keyboard,
            rule: gone.rule,
        });
        Edited {
            text,
            removed: removed.collect(),
            layers: self.goal.layers.clone(),
        }
    }
}
