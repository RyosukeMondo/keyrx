//! Where in the user's files something was written.

use std::fmt;

use keyrx_engine::RuleId;

/// A line of a file. The default is "unknown".
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Place {
    /// The file as the user knows it, e.g. a path; empty if there is none.
    pub file: String,
    /// 1-based, 0 if no single line is meant.
    pub line: u32,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.file.as_str(), self.line) {
            ("", 0) => Ok(()),
            ("", line) => write!(f, "line {line}"),
            (file, 0) => f.write_str(file),
            (file, line) => write!(f, "{file}:{line}"),
        }
    }
}

/// Something wrong, or worth knowing, and where.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Problem {
    pub place: Place,
    /// One sentence for the user.
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let place = self.place.to_string();
        if !place.is_empty() {
            write!(f, "{place}: ")?;
        }
        f.write_str(&self.message)
    }
}

/// A [`Place`] with the file as a number: every rule has one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct At {
    pub file: u16,
    pub line: u32,
}

/// The place of every rule of a keymap.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Places {
    files: Vec<String>,
    /// For each block of the keymap, for each of its rules.
    rules: Vec<Vec<At>>,
}

impl Places {
    pub(crate) fn new(files: Vec<String>, rules: Vec<Vec<At>>) -> Self {
        Self { files, rules }
    }

    /// Places in a single file, given the line of every rule of every block.
    #[must_use]
    pub fn in_one_file(file: String, lines: Vec<Vec<u32>>) -> Self {
        let place = |line| At { file: 0, line };
        let block = |lines: Vec<u32>| lines.into_iter().map(place).collect();
        Self::new(vec![file], lines.into_iter().map(block).collect())
    }

    /// Where the rule `rule` of the block number `block` was written.
    #[must_use]
    pub fn of(&self, block: usize, rule: RuleId) -> Option<Place> {
        let at = self.rules.get(block)?.get(rule.0 as usize)?;
        Some(self.place(*at))
    }

    /// Every file that was read, the profile itself first. A change in any of
    /// them can change the keymap.
    #[must_use]
    pub fn files(&self) -> &[String] {
        &self.files
    }

    pub(crate) fn place(&self, at: At) -> Place {
        Place {
            file: self
                .files
                .get(usize::from(at.file))
                .cloned()
                .unwrap_or_default(),
            line: at.line,
        }
    }
}
