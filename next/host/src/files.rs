//! Writing files of our own, without following a link that somebody put in
//! their place.

use std::fs::OpenOptions;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{ErrorKind, Result, Write};
use std::path::Path;

/// Writes a file so that a crash leaves either the old one or the new one. If
/// `file` is a link, the link is replaced and not what it points to.
pub fn replace(file: &Path, text: &str) -> Result<()> {
    let folder = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;
    let (new, mut out) = loop {
        // Std has no random numbers, but its hash maps begin with one.
        let number = RandomState::new().build_hasher().finish();
        let new = file.with_extension(format!("{number:016x}.new"));
        match private().create_new(true).open(&new) {
            Ok(out) => break (new, out),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    };
    let written = out
        .write_all(text.as_bytes())
        .and_then(|()| out.sync_all())
        .and_then(|()| std::fs::rename(&new, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    written
}

/// Two services would count each other's crashes. The lock ends with the file.
pub fn lock(state: &Path) -> std::result::Result<std::fs::File, String> {
    let file = state.join("lock");
    let said = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
    let mut options = private();
    options.create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(
        &mut options,
        nix::fcntl::OFlag::O_NOFOLLOW.bits(),
    );
    let lock = options.open(&file).map_err(|e| said(&e))?;
    lock.try_lock()
        .map_err(|_| said(&"another service runs with this state folder"))?;
    Ok(lock)
}

fn private() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_link_is_replaced_and_what_it_points_to_stays() {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        std::fs::write(at("precious"), "mine").unwrap();
        // The file, and the name that was used before to write it.
        for name in ["kept.json", "kept.new"] {
            symlink(at("precious"), at(name)).unwrap();
        }
        replace(&at("kept.json"), "new").unwrap();
        let read = |name: &str| std::fs::read_to_string(at(name)).unwrap();
        assert_eq!(
            (read("kept.json"), read("precious")),
            ("new".into(), "mine".into())
        );
        assert!(!at("kept.json").is_symlink());
    }

    #[test]
    fn nothing_is_left_behind_when_it_fails() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("crashes")).unwrap();
        assert!(replace(&folder.path().join("crashes"), "1").is_err());
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn the_lock_is_not_taken_through_a_link_and_only_once() {
        let folder = tempfile::tempdir().unwrap();
        let precious = folder.path().join("precious");
        std::fs::write(&precious, "mine").unwrap();
        symlink(&precious, folder.path().join("lock")).unwrap();
        assert!(lock(folder.path()).is_err());
        assert_eq!(std::fs::read_to_string(&precious).unwrap(), "mine");
        std::fs::remove_file(folder.path().join("lock")).unwrap();
        let _first = lock(folder.path()).unwrap();
        assert!(lock(folder.path()).unwrap_err().contains("another service"));
    }
}
