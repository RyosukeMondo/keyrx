//! The profile folder. Scripts are only read: every way to write goes through
//! [`Files::writable`], and that knows one form.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use keyrx_profile::Form;
use serde::{Deserialize, Serialize};

use crate::link::lock;
use crate::Refusal;

const LARGEST: u64 = 1024 * 1024;

/// A profile as it is in its file.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Text {
    pub form: String,
    /// The name of the file, without its folder.
    pub file: String,
    pub text: String,
}

struct Found {
    name: String,
    form: Form,
    path: PathBuf,
}

/// A file on trial, with the text to put back.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
struct Trial {
    path: PathBuf,
    old: String,
    new: String,
    /// The request that began it.
    #[serde(skip)]
    id: u64,
}

/// To undo [`Files::begin`] when the service refuses.
pub struct Begun {
    path: PathBuf,
    text: String,
    before: Option<Trial>,
}

type Stamp = (Option<SystemTime>, u64);

#[derive(Default)]
struct Now {
    trial: Option<Trial>,
    seen: Option<BTreeMap<String, Stamp>>,
}

pub struct Files {
    folder: PathBuf,
    /// Remembers a trial, for a window that dies meanwhile.
    memory: PathBuf,
    now: Mutex<Now>,
}

fn said(path: &Path, e: impl std::fmt::Display) -> Refusal {
    Refusal::files(format!("{}: {e}", path.display()))
}

fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path).map_or((None, 0), |m| (m.modified().ok(), m.len()))
}

/// Leaves either the old file or the new one, whatever happens meanwhile.
fn replace(path: &Path, text: &str) -> Result<(), Refusal> {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(".new");
    let new = path.with_file_name(name);
    let write = || {
        let mut file = std::fs::File::create(&new)?;
        if let Ok(old) = std::fs::metadata(path) {
            file.set_permissions(old.permissions())?;
        }
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&new, path)
    };
    write().map_err(|e: std::io::Error| said(path, e))
}

/// The same rule as `goodName` in `src/backend/types.ts`.
fn good_name(name: &str) -> bool {
    let fits = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-');
    name.starts_with(char::is_alphanumeric) && name.chars().all(fits) && name.chars().count() <= 64
}

impl Files {
    /// Opens the folder, and ends a trial that a window before left behind.
    #[must_use]
    pub fn new(folder: PathBuf, state: &Path) -> Self {
        let memory = state.join("app-trial.json");
        let left = std::fs::read_to_string(&memory).ok();
        let trial = left.and_then(|text| serde_json::from_str(&text).ok());
        let now = Now { trial, seen: None };
        let files = Self {
            folder,
            memory,
            now: Mutex::new(now),
        };
        files.give_up();
        files
    }

    /// The names are made as the service makes them.
    fn list(&self) -> Result<Vec<Found>, Refusal> {
        let entries = match std::fs::read_dir(&self.folder) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(|e| said(&self.folder, e))?,
        };
        let mut found: Vec<_> = entries
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let form = Form::of(&path)?;
                let name = path.file_stem()?.to_str()?.to_owned();
                path.is_file().then_some(Found { name, form, path })
            })
            .collect();
        let names: Vec<_> = found.iter().map(|f| f.name.clone()).collect();
        for file in &mut found {
            if names.iter().filter(|n| **n == file.name).count() > 1 {
                file.name = format!("{}.{}", file.name, file.form.ending());
            }
        }
        Ok(found)
    }

    fn find(&self, name: &str) -> Result<Found, Refusal> {
        let found = self.list()?.into_iter().find(|f| f.name == name);
        found.ok_or_else(|| {
            Refusal::new("no_such_profile", format!("there is no profile \"{name}\""))
        })
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The file of a profile, to open it in an editor.
    ///
    /// # Errors
    ///
    /// When there is no such profile.
    pub fn path(&self, name: &str) -> Result<PathBuf, Refusal> {
        Ok(self.find(name)?.path)
    }

    /// # Errors
    ///
    /// When there is no such profile, or it cannot be read.
    pub fn read(&self, name: &str) -> Result<Text, Refusal> {
        let Found { form, path, .. } = self.find(name)?;
        if stamp(&path).1 > LARGEST {
            return Err(said(&path, "too large for a profile"));
        }
        let text = std::fs::read_to_string(&path).map_err(|e| said(&path, e))?;
        let file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let form = form.ending().to_owned();
        Ok(Text { form, file, text })
    }

    /// Where a profile may be written. A link is followed first, so that one
    /// with the right ending cannot lead to a script.
    fn writable(&self, name: &str) -> Result<PathBuf, Refusal> {
        let found = self.find(name)?;
        let real = std::fs::canonicalize(&found.path).map_err(|e| said(&found.path, e))?;
        let right = |p: &Path| Form::of(p).is_some_and(Form::editable);
        if right(&found.path) && right(&real) {
            Ok(real)
        } else {
            Err(said(&found.path, "a script; the app never writes one"))
        }
    }

    /// Writes a new profile.
    ///
    /// # Errors
    ///
    /// When the name is not a plain one or is taken, by a script too.
    pub fn create(&self, name: &str, text: &str) -> Result<(), Refusal> {
        if !good_name(name) {
            return Err(Refusal::files(format!(
                "\"{name}\" cannot be the name of a profile"
            )));
        }
        std::fs::create_dir_all(&self.folder).map_err(|e| said(&self.folder, e))?;
        let path = self
            .folder
            .join(format!("{name}.{}", Form::Settings.ending()));
        if self
            .folder
            .join(format!("{name}.{}", Form::Script.ending()))
            .exists()
        {
            return Err(said(&path, "there is a script with this name"));
        }
        let mut now = lock(&self.now);
        let new = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        let written = new.and_then(|mut file| file.write_all(text.as_bytes()));
        written.map_err(|e| said(&path, e))?;
        now.saw(&path);
        Ok(())
    }

    /// Writes `text` for the trial that request `id` will begin.
    ///
    /// # Errors
    ///
    /// When the profile is a script or cannot be written.
    pub fn begin(&self, name: &str, text: &str, id: u64) -> Result<Begun, Refusal> {
        let path = self.writable(name)?;
        let mut now = lock(&self.now);
        if now.trial.as_ref().is_some_and(|t| t.path != path) {
            now.end(&self.memory, false);
        }
        let here = std::fs::read_to_string(&path).map_err(|e| said(&path, e))?;
        let before = now.trial.take();
        // Still on trial: what to go back to is older than what is there now.
        let old = before
            .as_ref()
            .filter(|t| t.new == here)
            .map_or_else(|| here.clone(), |t| t.old.clone());
        let trial = Trial {
            path: path.clone(),
            old,
            new: text.to_owned(),
            id,
        };
        self.remember(&trial)?;
        replace(&path, text)?;
        now.trial = Some(trial);
        now.saw(&path);
        Ok(Begun {
            path,
            text: here,
            before,
        })
    }

    fn remember(&self, trial: &Trial) -> Result<(), Refusal> {
        let folder = self.memory.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(folder).map_err(|e| said(folder, e))?;
        let text = serde_json::to_string(trial).map_err(|e| said(&self.memory, e))?;
        replace(&self.memory, &text)
    }

    /// The service refused: everything is as before [`Files::begin`].
    pub fn refused(&self, begun: Begun) {
        let mut now = lock(&self.now);
        let _ = replace(&begun.path, &begun.text);
        now.saw(&begun.path);
        now.trial = begun.before;
        match &now.trial {
            Some(trial) => drop(self.remember(trial)),
            None => drop(std::fs::remove_file(&self.memory)),
        }
    }

    /// The trial that request `id` began has ended.
    pub fn ended(&self, id: u64, kept: bool) {
        let mut now = lock(&self.now);
        if now.trial.as_ref().is_some_and(|t| t.id == id) {
            now.end(&self.memory, kept);
        }
    }

    /// Puts the old text back; for a window that closes.
    pub fn give_up(&self) {
        lock(&self.now).end(&self.memory, false);
    }

    /// Profiles that somebody else saved since the last call.
    pub fn changed(&self) -> Vec<String> {
        let mut now = lock(&self.now);
        let Ok(found) = self.list() else {
            return Vec::new();
        };
        let here: BTreeMap<_, _> = found
            .iter()
            .map(|f| (f.name.clone(), stamp(&f.path)))
            .collect();
        let before = now.seen.replace(here.clone());
        let Some(before) = before else {
            return Vec::new();
        };
        here.into_iter()
            .filter(|(name, stamp)| before.get(name) != Some(stamp))
            .map(|(name, _)| name)
            .collect()
    }
}

impl Now {
    /// This program wrote it, so it is no news.
    fn saw(&mut self, path: &Path) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        if let Some(seen) = &mut self.seen {
            seen.insert(name.into_owned(), stamp(path));
        }
    }

    fn end(&mut self, memory: &Path, kept: bool) {
        let Some(trial) = self.trial.take() else {
            return;
        };
        // A file that was saved elsewhere meanwhile belongs to whoever did.
        let same = std::fs::read_to_string(&trial.path).is_ok_and(|text| text == trial.new);
        if !kept && same && replace(&trial.path, &trial.old).is_err() {
            // Not written: the memory stays for the next start.
            return;
        }
        self.saw(&trial.path);
        let _ = std::fs::remove_file(memory);
    }
}
