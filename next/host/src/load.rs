//! Reading a profile, whatever form it is written in.
//!
//! The host never looks into a profile and never writes to one. It knows the
//! file, the [`Keymap`] that comes out, and a plain text form of a keymap that
//! it may keep for itself.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use keyrx_engine::Keymap;
use serde::{Deserialize, Serialize};

/// A line of a file. A profile can consist of several files.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Place {
    pub file: String,
    pub line: u32,
}

/// Something wrong in a profile, or something odd.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Problem {
    pub place: Option<Place>,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.place {
            Some(Place { file, line }) => write!(f, "{file}, line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// Finds the place for the `line` of a [`keyrx_engine::Rule`].
pub type PlaceOf = Arc<dyn Fn(u32) -> Option<Place> + Send + Sync>;

/// A profile that can be used.
#[derive(Clone)]
pub struct Loaded {
    pub keymap: Arc<Keymap>,
    /// The form it is written in: the ending of its file.
    pub form: String,
    /// Odd but allowed.
    pub notes: Vec<Problem>,
    pub place_of: PlaceOf,
}

/// Reads profiles. It is called away from the key loop, because it may take
/// long.
pub trait Loader: Send + Sync {
    /// The file endings it reads, without the dot.
    fn endings(&self) -> &[&str];

    /// Reads the profile in `file` and the files it asks for.
    ///
    /// # Errors
    ///
    /// Everything that is wrong with it.
    fn load(&self, file: &Path) -> Result<Loaded, Vec<Problem>>;

    /// A text of one file that means the same as `keymap`.
    ///
    /// # Errors
    ///
    /// When it cannot be written down.
    fn plain(&self, keymap: &Keymap) -> Result<String, Problem>;

    /// Reads what [`Loader::plain`] wrote.
    ///
    /// # Errors
    ///
    /// When it is damaged.
    fn read_plain(&self, text: &str) -> Result<Loaded, Vec<Problem>>;
}

/// Profiles read by `keyrx-config`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConfigFiles;

impl ConfigFiles {
    fn read(text: &str, file: &str) -> Result<Loaded, Vec<Problem>> {
        let file = file.to_owned();
        let place_of: PlaceOf = Arc::new(move |line| {
            let file = file.clone();
            (line > 0).then_some(Place { file, line })
        });
        let ours = |p: keyrx_config::Problem| Problem {
            place: place_of(p.line),
            message: p.message,
        };
        let keymap = keyrx_config::parse(text)
            .map_err(|problems| problems.into_iter().map(ours).collect::<Vec<_>>())?;
        Ok(Loaded {
            notes: keyrx_config::notes(&keymap).into_iter().map(ours).collect(),
            keymap: Arc::new(keymap),
            form: keyrx_config::FILE_ENDING.to_owned(),
            place_of,
        })
    }
}

/// Without this a profile called `/dev/zero` would fill the memory.
const LONGEST: u64 = 4 << 20;

fn read_text(file: &Path) -> Result<String, String> {
    let about = std::fs::metadata(file).map_err(|e| e.to_string())?;
    if !about.is_file() {
        return Err("it is not a file".into());
    }
    if about.len() > LONGEST {
        return Err("it is larger than 4 MB".into());
    }
    std::fs::read_to_string(file).map_err(|e| e.to_string())
}

impl Loader for ConfigFiles {
    fn endings(&self) -> &[&str] {
        &[keyrx_config::FILE_ENDING]
    }

    fn load(&self, file: &Path) -> Result<Loaded, Vec<Problem>> {
        let text = read_text(file).map_err(|message| {
            vec![Problem {
                place: None,
                message: format!("{} cannot be read: {message}", file.display()),
            }]
        })?;
        let name = file.file_name().unwrap_or(file.as_os_str());
        Self::read(&text, &name.to_string_lossy())
    }

    fn plain(&self, keymap: &Keymap) -> Result<String, Problem> {
        keyrx_config::write(keymap).map_err(|e| Problem {
            place: None,
            message: e.to_string(),
        })
    }

    fn read_plain(&self, text: &str) -> Result<Loaded, Vec<Problem>> {
        Self::read(text, "the kept copy")
    }
}
