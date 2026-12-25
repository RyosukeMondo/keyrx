//! Loads a profile, whichever form it has.
//!
//! ```text
//! a settings file --> keyrx-config --\
//!                                     >-- Loaded { keymap, places, notes, form }
//! a script --------> keyrx-script ---/
//! ```
//!
//! Everything else uses only this crate, so nothing else can tell the forms
//! apart except by asking [`Loaded::form`].
#![forbid(unsafe_code)]

#[cfg(not(target_family = "wasm"))]
pub mod apart;
mod copy;
mod files;

use std::path::Path;
use std::sync::Arc;

pub use copy::{editable_copy, same_meaning, write_editable_copy, CopyError};
pub use files::{beside, here, Files};
use keyrx_engine::{Keymap, RuleId};
pub use keyrx_script::{Host, Imported, Importer, Limits, NoFiles, Place, Places, Problem};

/// How a profile is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// A settings file: programs may change it.
    Settings,
    /// A script: only its author changes it.
    Script,
}

impl Form {
    /// Both, the one for everybody first.
    pub const ALL: [Self; 2] = [Self::Settings, Self::Script];

    /// What the file name ends in, without the dot.
    #[must_use]
    pub const fn ending(self) -> &'static str {
        match self {
            Self::Settings => keyrx_config::FILE_ENDING,
            Self::Script => keyrx_script::FILE_ENDING,
        }
    }

    /// The form of the file called `path`, by its ending.
    #[must_use]
    pub fn of(path: &Path) -> Option<Self> {
        let ending = path.extension()?.to_str()?;
        Self::ALL
            .into_iter()
            .find(|form| form.ending().eq_ignore_ascii_case(ending))
    }

    /// Whether a program may write to such a file.
    #[must_use]
    pub const fn editable(self) -> bool {
        matches!(self, Self::Settings)
    }
}

/// A profile ready to use.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Loaded {
    pub keymap: Keymap,
    pub form: Form,
    /// What is allowed but probably not meant, and what a script printed.
    pub notes: Vec<Problem>,
    /// File and line of every rule, and the files that were read.
    pub places: Places,
}

/// Loads the profile in the file `path`, in this process. Nothing stops a
/// script for sure here: a program reads a file of somebody else with
/// [`apart::load`].
///
/// # Errors
///
/// Every problem found; a script stops at its first.
pub fn load(path: &Path) -> Result<Loaded, Vec<Problem>> {
    let name = path.display().to_string();
    let form = Form::of(path).ok_or_else(|| {
        let [a, b] = Form::ALL.map(Form::ending);
        problem(&name, format!("the name of a profile ends in .{a} or .{b}"))
    })?;
    let most = Limits::default().file_bytes;
    let text = files::profile(path, form, most).map_err(|message| problem(&name, message))?;
    load_text(&name, &text, form, &here(Arc::new(Files::new())))
}

fn problem(file: &str, message: String) -> Vec<Problem> {
    let place = Place {
        file: file.to_owned(),
        line: 0,
    };
    vec![Problem { place, message }]
}

/// Loads a profile from its text; `name` stands for it in messages, and `host`
/// gives a script the files it loads.
///
/// # Errors
///
/// Like [`load`].
pub fn load_text(name: &str, text: &str, form: Form, host: &Host) -> Result<Loaded, Vec<Problem>> {
    let in_file = |p: keyrx_config::Problem| Problem {
        place: Place {
            file: name.to_owned(),
            line: p.line,
        },
        message: p.message,
    };
    match form {
        Form::Settings => {
            let keymap = keyrx_config::parse(text)
                .map_err(|all| all.into_iter().map(in_file).collect::<Vec<_>>())?;
            let lines = keymap.blocks.iter();
            let lines = lines.map(|b| b.rules().iter().map(|r| (0, r.line)).collect());
            let places = Places::new(vec![name.to_owned()], lines.collect());
            let notes = keyrx_config::notes(&keymap).into_iter().map(in_file);
            Ok(Loaded {
                notes: notes.collect(),
                keymap,
                form,
                places,
            })
        }
        Form::Script => {
            let script = keyrx_script::run(name, text, host, &Limits::default())
                .map_err(|problem| vec![problem])?;
            let mut notes = script.notes;
            notes.extend(notes_on(&script.keymap, &script.places));
            Ok(Loaded {
                keymap: script.keymap,
                form,
                notes,
                places: script.places,
            })
        }
    }
}

/// The notes on `keymap`, which only know lines, with the right files.
fn notes_on(keymap: &Keymap, places: &Places) -> Vec<Problem> {
    let (numbered, places) = numbered(keymap, places);
    let notes = keyrx_config::notes(&numbered).into_iter();
    let note = |note: keyrx_config::Problem| Problem {
        place: (note.line as usize)
            .checked_sub(1)
            .and_then(|at| places.get(at).cloned())
            .unwrap_or_default(),
        message: note.message,
    };
    notes.map(note).collect()
}

/// `keymap` where the line of each rule is its number, counted from 1 over all
/// blocks, and the place for each number. A [`Rule`](keyrx_engine::Rule) has
/// room for a line but not for a file; who only sees rules can look it up here.
#[must_use]
pub fn numbered(keymap: &Keymap, places: &Places) -> (Keymap, Vec<Place>) {
    let mut all = Vec::new();
    let mut blocks = Vec::new();
    for (at, block) in keymap.blocks.iter().enumerate() {
        let mut ids = (0..).map(RuleId);
        blocks.push(copy::with_lines(block, || {
            let place = ids.next().and_then(|id| places.of(at, id));
            all.push(place.unwrap_or_default());
            u32::try_from(all.len()).unwrap_or(0)
        }));
    }
    let layers = keymap.layers.clone();
    (Keymap { blocks, layers }, all)
}
