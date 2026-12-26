//! The profile folder. Scripts are only read: every way to write goes through
//! [`Files::writable`], and that knows one form.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use keyrx_profile::Form;
use serde::{Deserialize, Serialize};

use crate::link::lock;
use crate::{replace, Refusal};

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
    /// What was written.
    new: String,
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

fn replace(path: &Path, text: &str) -> Result<(), Refusal> {
    replace::replace(path, text).map_err(|e| said(path, e))
}

/// Only over the text `was`; `false`: the file is somebody else's by now.
fn replace_text(path: &Path, was: &str, text: &str) -> Result<bool, Refusal> {
    let put = replace::ready(path, text).and_then(|new| new.put_over(was));
    put.map_err(|e| said(path, e))
}

/// Takes a trial out of the file: `old` again, or, if somebody else saved it
/// meanwhile, theirs without what the trial had changed. `true`: it is `old`,
/// so nobody has to look at it anew. Where both wrote the same, it stays.
fn take_out(path: &Path, new: &str, old: &str) -> Result<bool, Refusal> {
    if replace_text(path, new, old)? {
        return Ok(true);
    }
    let here = std::fs::read_to_string(path).map_err(|e| said(path, e))?;
    if let Some(text) = keyrx_web::take_back(&here, new, old) {
        // Saved again in this very moment, it stays as it is.
        replace_text(path, &here, &text)?;
    }
    Ok(false)
}

fn changed() -> Refusal {
    Refusal::new("changed", "the file says something else by now")
}

fn editable(path: &Path) -> bool {
    Form::of(path).is_some_and(Form::editable)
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
        // Whatever that file says, a script is not written.
        let trial = trial.filter(|t: &Trial| editable(&t.path));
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
        if editable(&found.path) && editable(&real) {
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
        // The names in the list have endings where two are the same.
        let taken = |f: &Found| f.path.file_stem().is_some_and(|stem| stem == name);
        if self.list()?.iter().any(taken) {
            return Err(said(&path, "there is a profile with this name"));
        }
        let mut now = lock(&self.now);
        replace::create(&path, text, 0o666).map_err(|e| said(&path, e))?;
        now.saw(&path);
        Ok(())
    }

    /// Writes `text` for the trial that request `id` will begin. It was made of
    /// the text `was`: whatever else the file says by now belongs to somebody
    /// else and is not written over.
    ///
    /// # Errors
    ///
    /// When the profile is a script or cannot be written, and `changed` if the
    /// file says something else than `was`.
    pub fn begin(&self, name: &str, text: &str, was: &str, id: u64) -> Result<Begun, Refusal> {
        let path = self.writable(name)?;
        let mut now = lock(&self.now);
        if now.trial.as_ref().is_some_and(|t| t.path != path) {
            now.end(&self.memory, false);
        }
        let here = std::fs::read_to_string(&path).map_err(|e| said(&path, e))?;
        // Still on trial: what to go back to is older than what is there now.
        let on_trial = now.trial.as_ref().filter(|t| t.new == here);
        let old = on_trial.map_or_else(|| here.clone(), |t| t.old.clone());
        if old != was {
            return Err(changed());
        }
        let before = now.trial.take();
        let trial = Trial {
            path: path.clone(),
            old,
            new: text.to_owned(),
            id,
        };
        self.remember(&trial)?;
        let put = replace_text(&path, &here, text);
        if !matches!(put, Ok(true)) {
            self.remember_only(before.as_ref());
            now.trial = before;
            return Err(put.err().unwrap_or_else(changed));
        }
        now.trial = Some(trial);
        now.saw(&path);
        Ok(Begun {
            path,
            text: here,
            new: text.to_owned(),
            before,
        })
    }

    fn remember(&self, trial: &Trial) -> Result<(), Refusal> {
        let folder = self.memory.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(folder).map_err(|e| said(folder, e))?;
        let text = serde_json::to_string(trial).map_err(|e| said(&self.memory, e))?;
        replace(&self.memory, &text)
    }

    fn remember_only(&self, trial: Option<&Trial>) {
        match trial {
            Some(trial) => drop(self.remember(trial)),
            None => drop(std::fs::remove_file(&self.memory)),
        }
    }

    /// The service refused: everything is as before [`Files::begin`], but for a
    /// file that somebody else has saved since.
    pub fn refused(&self, begun: Begun) {
        let mut now = lock(&self.now);
        if matches!(take_out(&begun.path, &begun.new, &begun.text), Ok(true)) {
            now.saw(&begun.path);
        }
        now.trial = begun.before;
        self.remember_only(now.trial.as_ref());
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
        // What somebody else saved meanwhile stays, and then it is news.
        let same = if kept {
            std::fs::read_to_string(&trial.path).is_ok_and(|text| text == trial.new)
        } else {
            let put = take_out(&trial.path, &trial.new, &trial.old);
            if put.is_err() && trial.path.exists() {
                // Not written: the memory stays for the next start.
                return;
            }
            matches!(put, Ok(true))
        };
        if same {
            self.saw(&trial.path);
        }
        let _ = std::fs::remove_file(memory);
    }
}
