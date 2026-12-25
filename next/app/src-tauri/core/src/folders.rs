//! Where the socket and the profiles are: the same places and the same
//! variables as `next/host/src/options.rs`.

use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::path::PathBuf;

use crate::Refusal;

const FOLDER: &str = "keyrx-next";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    pub socket: PathBuf,
    pub profiles: PathBuf,
    pub state: PathBuf,
}

impl Folders {
    /// Reads the variables with `get`.
    ///
    /// # Errors
    ///
    /// When there is neither a variable nor a default. A shared folder like
    /// `/tmp` is no default: others could put their own socket there.
    pub fn find(get: impl Fn(&str) -> Option<OsString>) -> Result<Self, Refusal> {
        let set = |name: &str| get(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let base = |name: &str| set(name).filter(|p| p.is_absolute());
        let home = |below: &str| base("HOME").map(|h| h.join(below));
        let missing = |what: &str| Refusal::files(format!("{what} is not set"));
        let windows = cfg!(windows);
        #[cfg(not(windows))]
        let runtime = || base("XDG_RUNTIME_DIR").map(|r| r.join(FOLDER).join("control.sock"));
        #[cfg(windows)]
        let runtime = || keyrx_os_windows::windows::pipe::usual_name().ok();
        let config = || {
            let own = if windows {
                "APPDATA"
            } else {
                "XDG_CONFIG_HOME"
            };
            base(own).or_else(|| home(".config").filter(|_| !windows))
        };
        let state = || {
            let own = if windows {
                "LOCALAPPDATA"
            } else {
                "XDG_STATE_HOME"
            };
            base(own).or_else(|| home(".local/state").filter(|_| !windows))
        };
        Ok(Self {
            socket: set("KEYRX_SOCKET")
                .or_else(runtime)
                .ok_or_else(|| missing("XDG_RUNTIME_DIR"))?,
            profiles: set("KEYRX_PROFILES")
                .or_else(|| config().map(|c| c.join(FOLDER).join("profiles")))
                .ok_or_else(|| missing("HOME"))?,
            state: set("KEYRX_STATE")
                .or_else(|| state().map(|s| s.join(FOLDER)))
                .ok_or_else(|| missing("HOME"))?,
        })
    }

    /// Two windows would put back each other's trials. The file that is
    /// returned has to live as long as the window.
    ///
    /// # Errors
    ///
    /// When there is a window already.
    pub fn only_one(&self) -> Result<File, Refusal> {
        let said =
            |e: &dyn std::fmt::Display| Refusal::files(format!("{}: {e}", self.state.display()));
        std::fs::create_dir_all(&self.state).map_err(|e| said(&e))?;
        let lock = self.state.join("app.lock");
        if lock.is_symlink() {
            return Err(said(&"app.lock is a link"));
        }
        // Never emptied: only the lock on it counts.
        let mut open = File::options();
        let open = open.write(true).create(true).truncate(false);
        let file = open.open(lock).map_err(|e| said(&e))?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(TryLockError::WouldBlock) => {
                Err(Refusal::new("open", "the window is open already"))
            }
            Err(TryLockError::Error(e)) => Err(said(&e)),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn defaults_and_variables() {
        let vars = |list: &'static [(&str, &str)]| {
            move |name: &str| {
                let found = list.iter().find(|(n, _)| *n == name);
                found.map(|(_, v)| OsString::from(v))
            }
        };
        let usual = Folders::find(vars(&[("HOME", "/h"), ("XDG_RUNTIME_DIR", "/run/1")])).unwrap();
        assert_eq!(
            usual.socket,
            PathBuf::from("/run/1/keyrx-next/control.sock")
        );
        assert_eq!(
            usual.profiles,
            PathBuf::from("/h/.config/keyrx-next/profiles")
        );
        assert_eq!(usual.state, PathBuf::from("/h/.local/state/keyrx-next"));
        let own = Folders::find(vars(&[("HOME", "/h"), ("KEYRX_SOCKET", "/x/s")])).unwrap();
        assert_eq!(own.socket, PathBuf::from("/x/s"));
        assert!(Folders::find(vars(&[("HOME", "/h")])).is_err());
    }

    #[test]
    fn one_window_at_a_time() {
        let dir = tempfile::TempDir::new().unwrap();
        let at = |name: &str| dir.path().join(name);
        let folders = Folders {
            socket: at("a"),
            profiles: at("b"),
            state: at("c"),
        };
        let first = folders.only_one().unwrap();
        assert_eq!(folders.only_one().unwrap_err().kind, "open");
        drop(first);
        folders.only_one().unwrap();
    }
}
