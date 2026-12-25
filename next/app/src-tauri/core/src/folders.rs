//! Where the socket and the profiles are. The service itself knows it
//! (`keyrx_host::options::Folders`): its variables, its places, in its order.

use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::path::PathBuf;

use keyrx_host::options;
#[cfg(unix)]
use keyrx_host::{platform::Platform, unix::Unix};

use crate::Refusal;

/// Where the service of this system listens if nobody says it, and where one
/// that was installed for the whole computer does.
fn known() -> (Option<PathBuf>, Option<PathBuf>) {
    #[cfg(unix)]
    return (Unix.usual_socket(), Unix.installed_socket());
    #[cfg(windows)]
    (keyrx_os_windows::windows::pipe::usual_name().ok(), None)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    /// Where the service may be: the first that answers is it.
    pub sockets: Vec<PathBuf>,
    pub profiles: PathBuf,
    pub state: PathBuf,
}

impl Folders {
    /// Reads the variables of the service (`KEYRX_...`) with `get`.
    ///
    /// # Errors
    ///
    /// When there is neither a variable nor a default. A shared folder like
    /// `/tmp` is no default: others could put their own socket there.
    pub fn find(get: impl Fn(&str) -> Option<OsString>) -> Result<Self, Refusal> {
        let set = |name: &str| get(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let (usual, installed) = known();
        let of_service = options::Folders {
            socket: set("KEYRX_SOCKET").or(usual),
            profiles: set("KEYRX_PROFILES"),
            state: set("KEYRX_STATE"),
        };
        Ok(Self {
            sockets: of_service.sockets(installed).map_err(Refusal::files)?,
            profiles: of_service.profiles().map_err(Refusal::files)?,
            state: of_service.state().map_err(Refusal::files)?,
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
    fn the_places_of_the_service() {
        let vars = |list: &'static [(&str, &str)]| {
            move |name: &str| {
                let found = list.iter().find(|(n, _)| *n == name);
                found.map(|(_, v)| OsString::from(v))
            }
        };
        let own = Folders::find(vars(&[
            ("KEYRX_SOCKET", "/x/s"),
            ("KEYRX_PROFILES", "/x/p"),
            ("KEYRX_STATE", "/x/t"),
        ]));
        let places = |all: &[&str]| all.iter().map(PathBuf::from).collect::<Vec<_>>();
        let expected = Folders {
            sockets: places(&["/x/s"]),
            profiles: "/x/p".into(),
            state: "/x/t".into(),
        };
        assert_eq!(own.unwrap(), expected);
        // Without a word: the installed service comes first.
        #[cfg(target_os = "linux")]
        {
            let own = Folders::find(vars(&[("KEYRX_PROFILES", "/x/p"), ("KEYRX_STATE", "/x/t")]));
            let first = own.unwrap().sockets.remove(0);
            assert_eq!(Some(first), Unix.installed_socket());
        }
    }

    #[test]
    fn one_window_at_a_time() {
        let dir = tempfile::TempDir::new().unwrap();
        let at = |name: &str| dir.path().join(name);
        let folders = Folders {
            sockets: vec![at("a")],
            profiles: at("b"),
            state: at("c"),
        };
        let first = folders.only_one().unwrap();
        assert_eq!(folders.only_one().unwrap_err().kind, "open");
        drop(first);
        folders.only_one().unwrap();
    }
}
