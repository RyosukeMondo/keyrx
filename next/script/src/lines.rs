//! Which file a line belongs to.
//!
//! Rhai knows the line of a call, but not always its file: a function given to
//! another file, `each(keys, |k| map(k, "VK_A"))`, runs there and still stands
//! here. So the files that one engine runs, a script and what it imports, are
//! read as if they stood below each other. Then no two of them share a line.

use rhai::Position;

use crate::place::At;

/// Rhai counts lines up to here and gives this number to all later ones.
const LAST: usize = u16::MAX as usize;

#[derive(Debug)]
struct Part {
    /// Lines above it.
    above: usize,
    lines: usize,
    file: u16,
}

/// The files of one engine, the first one at the top.
#[derive(Debug, Default)]
pub struct Lines(Vec<Part>);

impl Lines {
    /// How many lines must stand above `text`, the content of `file`.
    pub fn above(&mut self, file: u16, text: &str) -> Result<usize, String> {
        let lines = count(text);
        let known = |p: &&Part| p.file == file && p.lines >= lines;
        if let Some(part) = self.0.iter().find(known) {
            return Ok(part.above);
        }
        let above = self.0.last().map_or(0, |last| last.above + last.lines);
        if above > 0 && above + lines >= LAST {
            return Err(format!(
                "a script and the files it imports may have up to {LAST} lines together"
            ));
        }
        self.0.push(Part { above, lines, file });
        Ok(above)
    }

    /// The place Rhai means. Without a line only the file is known, and that
    /// only if there is just one.
    pub fn at(&self, position: Position) -> At {
        let line = position.line().unwrap_or(0);
        let part = if line == 0 {
            self.0.first().filter(|_| self.0.len() == 1)
        } else {
            self.0.iter().rev().find(|part| line > part.above)
        };
        let Some(part) = part else {
            return At::NOWHERE;
        };
        let line = if line == LAST { 0 } else { line };
        At {
            file: part.file,
            line: u32::try_from(line.saturating_sub(part.above)).unwrap_or(0),
        }
    }
}

/// Lines as Rhai counts them, which takes a lone `\r` for an end, too.
fn count(text: &str) -> usize {
    let ends = text.matches('\n').count() + text.matches('\r').count();
    ends - text.matches("\r\n").count() + 1
}

#[cfg(test)]
mod tests {
    use super::{Lines, LAST};
    use crate::place::At;
    use rhai::Position;

    #[test]
    fn every_line_has_one_file() {
        let mut lines = Lines::default();
        assert_eq!(lines.above(0, "a\nb\r\nc"), Ok(0));
        assert_eq!(lines.at(Position::NONE), At { file: 0, line: 0 });
        assert_eq!(lines.above(7, "a\rb"), Ok(3));
        assert_eq!(lines.above(0, "a"), Ok(0));
        let at = |line| lines.at(Position::new(line, 1));
        assert_eq!(at(3), At { file: 0, line: 3 });
        assert_eq!(at(4), At { file: 7, line: 1 });
        assert_eq!(at(5), At { file: 7, line: 2 });
        assert_eq!(lines.at(Position::NONE), At::NOWHERE);
        let long = "\n".repeat(LAST);
        assert!(lines.above(8, &long).is_err());
        let mut lines = Lines::default();
        assert_eq!(lines.above(1, &long), Ok(0));
        let end = lines.at(Position::new(u16::MAX, 1));
        assert_eq!(end, At { file: 1, line: 0 }, "which line is not known");
    }
}
