//! The profiles of a user, and the one that was kept.

use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use keyrx_engine::Keymap;
use serde::{Deserialize, Serialize};

use crate::load::{Loader, Problem};
use crate::orders::Profile;
use crate::protocol::{Fault, FaultKind};

/// Files with a known ending in one folder. They are only ever read.
pub struct Profiles {
    folder: PathBuf,
    loader: Arc<dyn Loader>,
    /// Reading may take this long.
    limit: Duration,
    /// A profile that took too long is still being read.
    busy: Arc<AtomicBool>,
}

/// A file in the folder.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Found {
    /// The file name without its ending, or with it if two would be the same.
    pub name: String,
    pub form: String,
    path: PathBuf,
}

impl Profiles {
    #[must_use]
    pub fn new(folder: PathBuf, loader: Arc<dyn Loader>, limit: Duration) -> Self {
        Self {
            folder,
            loader,
            limit,
            busy: Arc::default(),
        }
    }

    /// Every profile, by name. A folder that is not there is empty.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read.
    pub fn list(&self) -> Result<Vec<Found>, Fault> {
        let entries = match std::fs::read_dir(&self.folder) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(|e| self.unreadable(&e))?,
        };
        let mut found = Vec::new();
        for entry in entries {
            let path = entry.map_err(|e| self.unreadable(&e))?.path();
            let part = |part: Option<&OsStr>| part.and_then(OsStr::to_str).map(str::to_owned);
            let (Some(name), Some(form)) = (part(path.file_stem()), part(path.extension())) else {
                continue;
            };
            if self.loader.endings().contains(&form.as_str()) && path.is_file() {
                found.push(Found { name, form, path });
            }
        }
        let names: Vec<_> = found.iter().map(|f| f.name.clone()).collect();
        for file in &mut found {
            if names.iter().filter(|n| **n == file.name).count() > 1 {
                file.name = format!("{}.{}", file.name, file.form);
            }
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(found)
    }

    /// See [`Loader::plain`].
    ///
    /// # Errors
    ///
    /// When it cannot be written down.
    pub fn plain(&self, keymap: &Keymap) -> Result<String, Problem> {
        self.loader.plain(keymap)
    }

    fn unreadable(&self, error: &std::io::Error) -> Fault {
        let folder = self.folder.display();
        Fault::new(FaultKind::Files, format!("{folder}: {error}"))
    }

    /// Reads the profile called `name`, with or without its ending.
    ///
    /// # Errors
    ///
    /// When there is none, when it is wrong, or when reading takes too long.
    pub fn load(&self, name: &str) -> Result<Profile, Fault> {
        let mut found = self.list()?.into_iter();
        let found = found.find(|f| f.name == name || format!("{}.{}", f.name, f.form) == name);
        let found = found.ok_or_else(|| {
            let folder = self.folder.display();
            let message = format!("there is no profile \"{name}\" in {folder}");
            Fault::new(FaultKind::NoSuchProfile, message)
        })?;
        let loaded = self.in_time(&found)?.map_err(|problems| Fault {
            kind: FaultKind::BadProfile,
            message: format!("profile \"{}\" is not used: it has problems", found.name),
            problems,
        })?;
        Ok(Profile {
            name: found.name,
            loaded,
        })
    }

    /// A profile can be a program, so it is read on a thread of its own, one
    /// at a time.
    fn in_time(&self, found: &Found) -> Result<Result<crate::load::Loaded, Vec<Problem>>, Fault> {
        if self.busy.swap(true, Ordering::AcqRel) {
            let message = "another profile is still being read";
            return Err(Fault::new(FaultKind::Busy, message));
        }
        let (done, result) = mpsc::channel();
        let (loader, busy) = (Arc::clone(&self.loader), Arc::clone(&self.busy));
        let (path, limit) = (found.path.clone(), self.limit);
        let reading = std::thread::Builder::new().spawn(move || {
            let loaded = loader.load(&path, limit);
            busy.store(false, Ordering::Release);
            // Nobody listens any more if it took too long.
            let _ = done.send(loaded);
        });
        if let Err(e) = reading {
            self.busy.store(false, Ordering::Release);
            return Err(Fault::new(
                FaultKind::Busy,
                format!("no thread for it: {e}"),
            ));
        }
        result.recv_timeout(self.limit).map_err(|_| {
            let limit = self.limit.as_secs_f32();
            let message = format!(
                "profile \"{}\" took more than {limit} s to read",
                found.name
            );
            Fault::new(FaultKind::BadProfile, message)
        })
    }
}

/// The profile that was kept last, as it was then. A service starts with it,
/// so an edit that nobody tried cannot lock the user out at the next start.
pub struct Kept {
    file: PathBuf,
    loader: Arc<dyn Loader>,
}

#[derive(Serialize, Deserialize)]
struct KeptFile {
    profile: String,
    /// What it meant, see [`Loader::plain`].
    plain: String,
}

impl Kept {
    #[must_use]
    pub fn new(state: &Path, loader: Arc<dyn Loader>) -> Self {
        let file = state.join("kept.json");
        Self { file, loader }
    }

    /// Remembers `profile` for the next start.
    ///
    /// # Errors
    ///
    /// When it cannot be written. What was kept before is still there then.
    pub fn write(&self, profile: &Profile) -> Result<(), Fault> {
        let files = |e: String| Fault::new(FaultKind::Files, format!("it cannot be kept: {e}"));
        let plain = self.loader.plain(&profile.loaded.keymap);
        let plain = plain.map_err(|e| files(e.message))?;
        let profile = profile.name.clone();
        let text = serde_json::to_string(&KeptFile { profile, plain });
        let text = text.map_err(|e| files(e.to_string()))?;
        replace(&self.file, &text).map_err(|e| files(e.to_string()))
    }

    /// The profile to start with, and what the user should know about it.
    #[must_use]
    pub fn read(&self, profiles: &Profiles) -> (Option<Profile>, Vec<String>) {
        let text = match std::fs::read_to_string(&self.file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (None, Vec::new()),
            Err(e) => return (None, vec![format!("the kept profile cannot be read: {e}")]),
        };
        let kept = serde_json::from_str::<KeptFile>(&text).ok();
        let old = kept.and_then(|k| Some((self.loader.read_plain(&k.plain).ok()?, k)));
        let Some((copy, KeptFile { profile, plain })) = old else {
            let note = "the kept profile is damaged; choose one again with `keyrx profiles use`";
            return (None, vec![note.into()]);
        };
        let file = profiles.load(&profile);
        let same = |p: &Profile| {
            self.loader
                .plain(&p.loaded.keymap)
                .is_ok_and(|t| t == plain)
        };
        let why = match file {
            Ok(file) if same(&file) => return (Some(file), Vec::new()),
            Ok(_) => "was changed since it was kept".to_owned(),
            Err(fault) => format!("cannot be used now ({})", fault.message),
        };
        let note = format!(
            "the file of profile \"{profile}\" {why}; the kept version is in use. \
             `keyrx profiles use {profile}` tries the file"
        );
        let old = Profile {
            name: profile,
            loaded: copy,
        };
        (Some(old), vec![note])
    }
}

/// Writes a file so that a crash leaves either the old one or the new one.
pub(crate) fn replace(file: &Path, text: &str) -> std::io::Result<()> {
    let folder = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;
    let new = file.with_extension("new");
    let mut out = std::fs::File::create(&new)?;
    out.write_all(text.as_bytes())?;
    out.sync_all()?;
    std::fs::rename(&new, file)
}
