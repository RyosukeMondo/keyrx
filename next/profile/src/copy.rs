//! A script as a settings file that programs can change.

use std::fmt;
use std::io::Write as _;
use std::path::Path;

use keyrx_engine::{Action, Block, Hold, Keymap, LayerId, Rule, Term};

use crate::{Form, Loaded};

/// Why there is no copy.
#[derive(Debug)]
pub enum CopyError {
    /// The file is there already; it was not touched.
    Exists,
    /// A copy is never a script.
    NotSettings,
    /// The rules cannot be said in a settings file.
    NotSaid(String),
    Io(std::io::Error),
}

impl fmt::Display for CopyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exists => f.write_str("there is a file with this name already"),
            Self::NotSettings => write!(
                f,
                "the name of the copy must end in .{}",
                Form::Settings.ending()
            ),
            Self::NotSaid(why) => write!(f, "a settings file cannot say this: {why}"),
            Self::Io(e) => write!(f, "the copy cannot be written: {e}"),
        }
    }
}

impl std::error::Error for CopyError {}

/// The rules as the text of a settings file.
pub(crate) fn text(keymap: &Keymap) -> Result<String, keyrx_config::WriteError> {
    keyrx_config::write(keymap)
}

/// The text of a settings file that does the same as `loaded`, with a header
/// that says where it comes from. `name` is what the original is called.
///
/// # Errors
///
/// When a settings file has no way to say it.
pub fn editable_copy(loaded: &Loaded, name: &str) -> Result<String, CopyError> {
    let rules = text(&loaded.keymap).map_err(|e| CopyError::NotSaid(e.to_string()))?;
    // A name can contain anything, also the end of a line.
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    Ok(format!(
        "# Made from the script {name}.\n\
         # Its loops, functions and variables are written out here as single rules.\n\
         # The two files do not follow each other: a change in one is not in the other.\n\
         {rules}"
    ))
}

/// Writes [`editable_copy`] to a new file. An existing file is never changed.
///
/// # Errors
///
/// When the file exists, is not a settings file by its name, or cannot be written.
pub fn write_editable_copy(loaded: &Loaded, name: &str, to: &Path) -> Result<(), CopyError> {
    if Form::of(to) != Some(Form::Settings) {
        return Err(CopyError::NotSettings);
    }
    let text = editable_copy(loaded, name)?;
    let mut options = std::fs::OpenOptions::new();
    let file = options.write(true).create_new(true).open(to);
    let mut file = file.map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => CopyError::Exists,
        _ => CopyError::Io(e),
    })?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    written.map_err(|e| {
        // Half a profile is worse than none; this file is ours.
        let _ = std::fs::remove_file(to);
        CopyError::Io(e)
    })
}

/// Whether two keymaps do the same: the same keyboards in the same order, and
/// for each key the same rules in the order they are tried. The numbers of
/// layers and rules, the order of conditions, and lines do not matter.
#[must_use]
pub fn same_meaning(a: &Keymap, b: &Keymap) -> bool {
    let same_block = |(x, y): (&Block, &Block)| {
        let keys = |block: &Block| {
            let rules = block.rules().iter().filter(|r| !r.is_chord());
            let keys = rules.map(|r| r.key);
            keys.collect::<std::collections::BTreeSet<_>>()
        };
        let same_key = |&key| {
            let (x, y) = (x.candidates(key), y.candidates(key));
            let (x, y): (Vec<_>, Vec<_>) = (x.collect(), y.collect());
            let mut pairs = x.iter().zip(&y);
            x.len() == y.len() && pairs.all(|((_, x), (_, y))| same_rule((a, x), (b, y)))
        };
        x.pattern == y.pattern
            && keys(x) == keys(y)
            && keys(x).iter().all(same_key)
            && same_settings(x, y)
            && same_chords((a, x), (b, y))
    };
    a.blocks.len() == b.blocks.len() && a.blocks.iter().zip(&b.blocks).all(same_block)
}

/// Whether what is true for the whole keyboard is the same.
fn same_settings(x: &Block, y: &Block) -> bool {
    let told = x.hands().iter().chain(y.hands());
    let mut keys = told.map(|&(key, _)| key);
    x.chord_time() == y.chord_time()
        && x.exact_modifiers() == y.exact_modifiers()
        && keys.all(|k| x.hand(k) == y.hand(k))
}

/// Whether both have the same chords, and for each the same rules in the order
/// they are tried. The order of different chords does not matter.
fn same_chords((a, x): (&Keymap, &Block), (b, y): (&Keymap, &Block)) -> bool {
    let like = |block: &Block, rule: &Rule| -> Vec<Rule> {
        let same = block.chords().filter(|(_, r)| r.same_keys(rule));
        same.map(|(_, r)| r.clone()).collect()
    };
    let same = |(_, rule): (_, &Rule)| {
        let (x, y) = (like(x, rule), like(y, rule));
        x.len() == y.len() && x.iter().zip(&y).all(|(x, y)| same_rule((a, x), (b, y)))
    };
    x.chords().count() == y.chords().count() && x.chords().all(same)
}

/// Whether two rules of two keymaps say the same. A new action that names a
/// layer needs a line here; without it, copies of scripts that use it fail.
pub(crate) fn same_rule((a, x): (&Keymap, &Rule), (b, y): (&Keymap, &Rule)) -> bool {
    let name = |keymap: &'_ Keymap, id: LayerId| keymap.layers.get(usize::from(id.0)).cloned();
    let layer = |x: LayerId, y: LayerId| name(a, x) == name(b, y);
    let term = |x: &Term, y: &Term| match (x, y) {
        (Term::Layer(x, is), Term::Layer(y, too)) => is == too && layer(*x, *y),
        _ => x == y,
    };
    let within = |x: &Rule, y: &Rule, term: &dyn Fn(&Term, &Term) -> bool| {
        x.when.iter().all(|t| y.when.iter().any(|u| term(t, u)))
    };
    let action = match (&x.action, &y.action) {
        (Action::Layer(x), Action::Layer(y)) | (Action::Toggle(x), Action::Toggle(y)) => {
            layer(*x, *y)
        }
        (
            Action::TapHold {
                hold: Hold::Layer(on),
                ..
            },
            Action::TapHold {
                hold: Hold::Layer(too),
                ..
            },
        ) => layer(*on, *too) && with_layer(&x.action, *too) == y.action,
        (x, y) => x == y,
    };
    x.same_keys(y) && action && within(x, y, &term) && within(y, x, &|u, t| term(t, u))
}

/// `action` holding the layer `id`.
fn with_layer(action: &Action, id: LayerId) -> Action {
    let mut action = action.clone();
    if let Action::TapHold { hold, .. } = &mut action {
        *hold = Hold::Layer(id);
    }
    action
}

/// `block` with `line()` as the line of each rule in turn.
pub(crate) fn with_lines(block: &Block, mut line: impl FnMut() -> u32) -> Block {
    let rules = block.rules().iter().map(|rule| Rule {
        line: line(),
        ..rule.clone()
    });
    Block::new(block.pattern.clone(), rules.collect())
        .with_hands(block.hands().to_vec())
        .with_chord_time(block.chord_time())
        .with_exact_modifiers(block.exact_modifiers())
}
