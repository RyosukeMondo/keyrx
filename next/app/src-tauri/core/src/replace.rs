//! Writing files so that nothing but the named file can be hit.

use std::collections::hash_map::RandomState;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{Error, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// A new file. `mode` is for Unix; on Windows a file has the rights of its
/// folder, and the folders of keyrx are the user's own.
fn new_file(path: &Path, mode: u32) -> Result<File, Error> {
    let mut how = OpenOptions::new();
    how.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, mode);
    #[cfg(not(unix))]
    let _ = mode;
    how.open(path)
}

const TRIES: usize = 16;

/// A new file beside `path`, for this user only. Its name cannot be known
/// before, and `create_new` never opens what is there already, so a link that
/// somebody left leads nowhere.
fn beside(path: &Path) -> Result<(PathBuf, File), Error> {
    for _ in 0..TRIES {
        let mut name = OsString::from(".");
        name.push(path.file_name().unwrap_or_default());
        // Seeded by the system, another one for each call.
        name.push(format!(
            ".{:016x}.new",
            RandomState::new().build_hasher().finish()
        ));
        let new = path.with_file_name(name);
        match new_file(&new, 0o600) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            opened => return opened.map(|file| (new, file)),
        }
    }
    Err(Error::new(
        ErrorKind::AlreadyExists,
        "no free name for a new file",
    ))
}

/// A text that is written and on the disk, but not in its place yet: what is
/// slow is over before anybody looks whether the place is still the same.
pub struct Ready<'p> {
    new: PathBuf,
    path: &'p Path,
}

pub fn ready<'p>(path: &'p Path, text: &str) -> Result<Ready<'p>, Error> {
    let (new, mut file) = beside(path)?;
    let ready = Ready { new, path };
    let old = std::fs::symlink_metadata(path).ok();
    if let Some(old) = old.filter(std::fs::Metadata::is_file) {
        file.set_permissions(old.permissions())?;
    }
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    Ok(ready)
}

impl Ready<'_> {
    /// Leaves either the old file or the new one, whatever happens meanwhile.
    /// If the path is a link by now, the link is replaced and not what it leads
    /// to.
    pub fn put(self) -> Result<(), Error> {
        std::fs::rename(&self.new, self.path)
    }

    /// Only over the text `was`. `false`: somebody else saved the file, which
    /// stays as it is. Between this look and the new name lie two calls of the
    /// system and nothing else.
    pub fn put_over(self, was: &str) -> Result<bool, Error> {
        let same = std::fs::read(self.path)? == was.as_bytes();
        if same {
            self.put()?;
        }
        Ok(same)
    }
}

impl Drop for Ready<'_> {
    /// After it was put there is nothing with this name.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.new);
    }
}

pub fn replace(path: &Path, text: &str) -> Result<(), Error> {
    ready(path, text)?.put()
}

/// Writes a file that must not be there yet. A half-written one is removed.
pub fn create(path: &Path, text: &str, mode: u32) -> Result<(), Error> {
    let mut file = new_file(path, mode)?;
    let written = file.write_all(text.as_bytes());
    written.inspect_err(|_| drop(std::fs::remove_file(path)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn what_is_saved_between_the_writing_and_the_last_look_stays() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("work.toml");
        let text = || std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, "old").unwrap();
        let new = ready(&path, "new").unwrap();
        std::fs::write(&path, "by hand").unwrap();
        assert!(!new.put_over("old").unwrap());
        assert_eq!(text(), "by hand");
        assert!(ready(&path, "new").unwrap().put_over("by hand").unwrap());
        assert_eq!(text(), "new");
        // Neither way leaves another file behind.
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}
