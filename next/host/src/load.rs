//! Reading a profile, whatever form it is written in.
//!
//! The host never looks into a profile and never writes to one. It knows the
//! file, the [`Keymap`] that comes out, and a plain text form of a keymap that
//! it may keep for itself.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use keyrx_engine::Keymap;
use keyrx_profile::{Form, Places};
use serde::{Deserialize, Serialize};

/// Only the declarative settings format is writable from a screen.
#[must_use]
pub fn editable(path: &Path) -> bool {
    Form::of(path).is_some_and(Form::editable)
}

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

/// A profile that can be used.
#[derive(Clone)]
pub struct Loaded {
    pub keymap: Arc<Keymap>,
    /// The form it is written in: the ending of its file.
    pub form: String,
    /// Full path at load time, empty for text supplied in memory.
    pub path: String,
    /// Original file name with its ending, even when reading a kept copy.
    pub source_file: Option<String>,
    pub loaded_ms: u64,
    pub from_backup: bool,
    /// Odd but allowed.
    pub notes: Vec<Problem>,
    /// File and line of every rule.
    pub places: Places,
    /// Files in this folder are named without it.
    pub folder: PathBuf,
    /// The same for the same rules.
    pub fingerprint: String,
}

impl Loaded {
    /// The keymap where the line of each rule is its number, and the place for
    /// every number, counted from 1. Two files can have the same line.
    #[must_use]
    pub fn numbered(&self) -> (Keymap, Vec<Option<Place>>) {
        let (keymap, places) = keyrx_profile::numbered(&self.keymap, &self.places);
        let places = places.iter().map(|p| place(p, &self.folder)).collect();
        (keymap, places)
    }
}

/// Reads profiles. It is called away from the key loop, because it may take
/// long.
pub trait Loader: Send + Sync {
    /// The file endings it reads, without the dot.
    fn endings(&self) -> &[&str];

    /// Reads the profile in `file` and the files it asks for. After `limit`
    /// nobody wants the result any more.
    ///
    /// # Errors
    ///
    /// Everything that is wrong with it.
    fn load(&self, file: &Path, limit: Duration) -> Result<Loaded, Vec<Problem>>;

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

/// The first word of the command that reads a profile for another process.
pub const READER: &str = "read-profile";

/// Profiles read by `keyrx-profile`.
///
/// A script can take all memory or never end, and nothing in its own process
/// is sure to stop it. The process that holds the keyboards therefore never
/// runs one: it starts the program again, as [`READER`].
#[derive(Clone, Debug)]
pub struct ProfileFiles {
    /// `None`: read in this process.
    program: Option<PathBuf>,
}

impl ProfileFiles {
    /// Reads with `program`, which has to understand [`READER`].
    #[must_use]
    pub fn apart(program: PathBuf) -> Self {
        let program = Some(program);
        Self { program }
    }

    /// For tests that have no such program.
    #[must_use]
    pub fn in_this_process() -> Self {
        Self { program: None }
    }
}

/// The part of the process apart: never returns to the caller's work, only
/// gives the text to print.
#[must_use]
pub fn read_for_another(file: &Path, limit: Duration) -> String {
    #[cfg(unix)]
    {
        use rustix::process;
        // The keys of the parent come first. Without it a script is only
        // more of a burden.
        let _ = process::setpriority_process(None, 19);
        #[cfg(target_os = "linux")]
        let _ = process::set_parent_process_death_signal(Some(process::Signal::KILL));
    }
    // The parent says that it took too long, so it goes first.
    std::thread::spawn(move || {
        std::thread::sleep(limit + Duration::from_millis(100));
        std::process::exit(1);
    });
    keyrx_profile::apart::answer(file)
}

fn place(place: &keyrx_profile::Place, folder: &Path) -> Option<Place> {
    let file = Path::new(&place.file);
    let file = file.strip_prefix(folder).unwrap_or(file);
    let file = file.display().to_string();
    let line = place.line;
    (line > 0).then_some(Place { file, line })
}

fn ours(problems: Vec<keyrx_profile::Problem>, folder: &Path) -> Vec<Problem> {
    let our = |p: keyrx_profile::Problem| Problem {
        place: place(&p.place, folder),
        message: p.message,
    };
    problems.into_iter().map(our).collect()
}

/// FNV-1a over what the rules are, so that programs can compare it.
fn fingerprint(theirs: &keyrx_profile::Loaded) -> String {
    let text =
        keyrx_profile::editable_copy(theirs, "").unwrap_or_else(|_| format!("{:?}", theirs.keymap));
    let mix = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325, mix);
    format!("{hash:016x}")
}

pub(crate) fn full_path(file: &Path) -> String {
    let path = std::path::absolute(file).unwrap_or_else(|_| file.to_owned());
    path.display().to_string()
}

fn loaded(theirs: keyrx_profile::Loaded, file: Option<&Path>) -> Loaded {
    let folder = file.and_then(Path::parent).unwrap_or(Path::new(""));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Loaded {
        path: file.map(full_path).unwrap_or_default(),
        source_file: file
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .map(str::to_owned),
        loaded_ms: u64::try_from(now.as_millis()).unwrap_or(u64::MAX),
        from_backup: false,
        fingerprint: fingerprint(&theirs),
        keymap: Arc::new(theirs.keymap),
        form: theirs.form.ending().to_owned(),
        notes: ours(theirs.notes, folder),
        places: theirs.places,
        folder: folder.to_owned(),
    }
}

/// Bind an editor request to the exact UTF-8 file, including comments and BOM.
#[must_use]
pub fn reviewed_digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

// Parse only the checked bytes. Never follow imports, evaluate a script,
// or reopen the path after comparing the receipt.
pub(crate) fn reviewed(file: &Path, text: &str) -> Result<Loaded, Vec<Problem>> {
    let host = keyrx_profile::here(Arc::new(keyrx_profile::NoFiles));
    let source = text.strip_prefix('\u{feff}').unwrap_or(text);
    keyrx_profile::load_text(&full_path(file), source, Form::Settings, &host)
        .map(|theirs| loaded(theirs, Some(file)))
        .map_err(|errors| ours(errors, file.parent().unwrap_or(Path::new(""))))
}

/// Windows would open a console window for it.
fn without_a_window(command: &mut Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
    }
    let _ = command;
}

/// The endings of the files that can be profiles.
pub const ENDINGS: [&str; 2] = [Form::ALL[0].ending(), Form::ALL[1].ending()];

impl Loader for ProfileFiles {
    fn endings(&self) -> &[&str] {
        &ENDINGS
    }

    fn load(&self, file: &Path, limit: Duration) -> Result<Loaded, Vec<Problem>> {
        let result = match &self.program {
            None => keyrx_profile::load(file),
            Some(program) => {
                let mut command = Command::new(program);
                let limit = limit.as_millis().to_string();
                command.arg(READER).arg(limit).arg(file);
                without_a_window(&mut command);
                keyrx_profile::apart::load_apart(&mut command, file)
            }
        };
        match result {
            Ok(theirs) => Ok(loaded(theirs, Some(file))),
            Err(problems) => Err(ours(problems, file.parent().unwrap_or(Path::new("")))),
        }
    }

    fn plain(&self, keymap: &Keymap) -> Result<String, Problem> {
        let whole = keyrx_profile::Loaded {
            keymap: keymap.clone(),
            form: Form::Settings,
            notes: Vec::new(),
            places: Places::default(),
        };
        keyrx_profile::editable_copy(&whole, "that was kept").map_err(|e| Problem {
            place: None,
            message: e.to_string(),
        })
    }

    fn read_plain(&self, text: &str) -> Result<Loaded, Vec<Problem>> {
        let host = keyrx_profile::here(Arc::new(keyrx_profile::NoFiles));
        keyrx_profile::load_text("the kept copy", text, Form::Settings, &host)
            .map(|theirs| loaded(theirs, None))
            .map_err(|problems| ours(problems, Path::new("")))
    }
}
