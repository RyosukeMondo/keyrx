//! The profiles of a user, and the one that was kept.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use keyrx_engine::Keymap;
use serde::{Deserialize, Serialize};

use crate::files::replace;
use crate::load::{full_path, Loader, Problem};
use crate::orders::Profile;
use crate::protocol::{Fault, FaultKind, Reason};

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

impl Found {
    pub(crate) fn full_path(&self) -> String {
        full_path(&self.path)
    }
}

fn is_file_name(file: &str) -> bool {
    !file.contains(['/', '\\', ':', '\0']) && Path::new(file).extension().is_some()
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
        let found = self.find(name, |f| {
            f.name == name || format!("{}.{}", f.name, f.form) == name
        })?;
        self.read(found)
    }

    /// The displayed name may also be the stem of a different file.
    pub(crate) fn exact(&self, file: &str) -> Result<Found, Fault> {
        let valid = is_file_name(file);
        self.find(file, |f| {
            valid && f.path.file_name() == Some(OsStr::new(file))
        })
    }

    fn find(&self, name: &str, matches: impl FnMut(&Found) -> bool) -> Result<Found, Fault> {
        self.list()?.into_iter().find(matches).ok_or_else(|| {
            Fault::from(Reason::NoSuchProfile {
                profile: name.to_owned(),
                folder: self.folder.display().to_string(),
            })
        })
    }

    pub(crate) fn reviewed(&self, found: Found, digest: &str) -> Result<Profile, Fault> {
        use crate::load::{editable, reviewed, reviewed_digest};
        use std::io::Read;
        let refused = || {
            Fault::new(
                FaultKind::Busy,
                "確認後にファイルが変わりました。読み直してください。",
            )
        };
        let path = &found.path;
        if !editable(path) || !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err(refused());
        }
        let mut text = String::new();
        const LIMIT: u64 = 1024 * 1024;
        std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_string(&mut text))
            .map_err(|_| refused())?;
        if text.len() as u64 > LIMIT || reviewed_digest(text.as_bytes()) != digest {
            return Err(refused());
        }
        let loaded = reviewed(path, &text).map_err(|problems| Fault {
            problems,
            ..Reason::ProfileHasProblems {
                profile: found.name.clone(),
            }
            .into()
        })?;
        Ok(Profile {
            name: found.name,
            loaded,
        })
    }

    pub(crate) fn read(&self, found: Found) -> Result<Profile, Fault> {
        let loaded = self.in_time(&found)?.map_err(|problems| Fault {
            problems,
            ..Reason::ProfileHasProblems {
                profile: found.name.clone(),
            }
            .into()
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
            return Err(Reason::ProfileReading.into());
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
            let limit_ms = u64::try_from(self.limit.as_millis()).unwrap_or(u64::MAX);
            Fault::from(Reason::ProfileSlow {
                profile: found.name.clone(),
                limit_ms,
            })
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
    #[serde(default)]
    source_file: Option<String>,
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
        let files = |detail: String| Fault::from(Reason::CannotKeep { detail });
        let plain = self.loader.plain(&profile.loaded.keymap);
        let plain = plain.map_err(|e| files(e.message))?;
        let text = serde_json::to_string(&KeptFile {
            profile: profile.name.clone(),
            source_file: profile.loaded.source_file.clone(),
            plain,
        });
        let text = text.map_err(|e| files(e.to_string()))?;
        replace(&self.file, &text).map_err(|e| files(e.to_string()))
    }

    /// The profile to start with, and what the user should know about it.
    #[must_use]
    pub fn read(&self, profiles: &Profiles) -> (Option<Profile>, Vec<Reason>) {
        let text = match std::fs::read_to_string(&self.file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (None, Vec::new()),
            Err(e) => {
                let detail = e.to_string();
                return (None, vec![Reason::KeptUnreadable { detail }]);
            }
        };
        let kept = serde_json::from_str::<KeptFile>(&text).ok();
        let old = kept.and_then(|k| Some((self.loader.read_plain(&k.plain).ok()?, k)));
        let Some((mut copy, kept)) = old else {
            return (None, vec![Reason::KeptDamaged]);
        };
        let file = match &kept.source_file {
            Some(file) => profiles.exact(file).and_then(|found| profiles.read(found)),
            // Old copies only have the display name. Trust a match only for identical rules.
            None => profiles.load(&kept.profile),
        };
        let same = |p: &Profile| {
            self.loader
                .plain(&p.loaded.keymap)
                .is_ok_and(|t| t == kept.plain)
        };
        let name = kept.profile.clone();
        let note = match file {
            Ok(file) if same(&file) => return (Some(file), Vec::new()),
            Ok(_) => Reason::KeptChanged { profile: name },
            Err(fault) => Reason::KeptUnusable {
                profile: name,
                because: Box::new(fault.reason.unwrap_or(Reason::Other {
                    detail: fault.message,
                })),
            },
        };
        copy.path = full_path(&self.file);
        copy.from_backup = true;
        // Generated lines in the kept copy have no relation to the source.
        // Device and application warnings use these same places.
        copy.places = Default::default();
        for note in &mut copy.notes {
            note.place = None;
        }
        // Never pass a path from a damaged backup to the viewer as a file name.
        copy.source_file = kept.source_file.filter(|file| is_file_name(file));
        let old = Profile {
            name: kept.profile,
            loaded: copy,
        };
        (Some(old), vec![note])
    }
}
