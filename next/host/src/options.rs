//! What can be chosen when the service starts, and where its files are.
//!
//! The folder is called `keyrx-next`, so that nothing is shared with the old
//! daemon while both exist.

use std::path::PathBuf;
use std::time::Duration;

use clap::Args;
use serde::{Deserialize, Serialize};

use crate::choice::Choice;
use crate::client::Client;
use crate::platform::Platform;

const FOLDER: &str = "keyrx-next";

/// A variable that names a folder, and what is below the home folder without
/// it. Windows always has both.
#[cfg(not(windows))]
const CONFIG: (&str, &str) = ("XDG_CONFIG_HOME", ".config");
#[cfg(not(windows))]
const STATE: (&str, &str) = ("XDG_STATE_HOME", ".local/state");
#[cfg(windows)]
const CONFIG: (&str, &str) = ("APPDATA", "");
#[cfg(windows)]
const STATE: (&str, &str) = ("LOCALAPPDATA", "");
#[cfg(not(windows))]
const HOME: &str = "HOME";
#[cfg(windows)]
const HOME: &str = "APPDATA or LOCALAPPDATA";

/// Windows takes some time more to end a process that was stopped, and the
/// keyboard has to be back within 2 s.
const FREEZE_MS: u64 = if cfg!(windows) { 1_500 } else { 2_000 };

#[derive(Clone, Debug, Args, Serialize, Deserialize)]
pub struct Folders {
    /// The control socket, on Windows a pipe. Without it the commands try, on
    /// Linux, /run/keyrx-USER/control.sock (the installed service) and then
    /// $XDG_RUNTIME_DIR/keyrx-next/control.sock (`keyrx run` by hand), on macOS
    /// ~/.local/state/keyrx-next/control.sock
    #[arg(long, global = true, env = "KEYRX_SOCKET", value_name = "PATH")]
    pub socket: Option<PathBuf>,
    /// The folder with the profiles [default: ~/.config/keyrx-next/profiles,
    /// on Windows %APPDATA%\keyrx-next\profiles]
    #[arg(long, global = true, env = "KEYRX_PROFILES", value_name = "FOLDER")]
    pub profiles: Option<PathBuf>,
    /// Where the service remembers the kept profile and its crashes [default:
    /// ~/.local/state/keyrx-next, on Windows %LOCALAPPDATA%\keyrx-next]
    #[arg(long, global = true, env = "KEYRX_STATE", value_name = "FOLDER")]
    pub state: Option<PathBuf>,
}

fn folder(variable: &str, below_home: &str) -> Option<PathBuf> {
    let set = |name| std::env::var_os(name).filter(|v| !v.is_empty());
    let given = set(variable).map(PathBuf::from).filter(|p| p.is_absolute());
    let home = || Some(PathBuf::from(set("HOME")?).join(below_home));
    let base = given.or_else(|| (!below_home.is_empty()).then(home)?);
    base.map(|b| b.join(FOLDER))
}

impl Folders {
    /// # Errors
    ///
    /// When it is not given and there is no default: a shared folder like
    /// `/tmp` would let others put their own socket there.
    pub fn socket(&self) -> Result<PathBuf, String> {
        // macOS has no folder for this; the one for the state is private, too.
        let of_state = || cfg!(target_os = "macos").then(|| folder(STATE.0, STATE.1))?;
        let default = || folder("XDG_RUNTIME_DIR", "").or_else(of_state);
        let default = || default().map(|f| f.join("control.sock"));
        self.socket
            .clone()
            .or_else(default)
            .ok_or_else(|| "XDG_RUNTIME_DIR is not set: say --socket PATH".into())
    }

    /// Where a command looks for the service, in this order: only the place that
    /// was given; or that of an installed service (`installed`, from
    /// [`crate::platform::Platform::installed_socket`]), then that of one started
    /// by hand.
    ///
    /// # Errors
    ///
    /// When there is no place at all.
    pub fn sockets(&self, installed: Option<PathBuf>) -> Result<Vec<PathBuf>, String> {
        let installed = installed.filter(|_| self.socket.is_none());
        match (installed, self.socket()) {
            (Some(installed), by_hand) => Ok(std::iter::once(installed).chain(by_hand).collect()),
            (None, own) => own.map(|own| vec![own]),
        }
    }

    /// The first service that answers in one of these places.
    ///
    /// # Errors
    ///
    /// The places tried, when none answers.
    pub fn connect(&self, platform: &dyn Platform) -> Result<Client, String> {
        let mut tried = Vec::new();
        for place in self.sockets(platform.installed_socket())? {
            match platform.connect(&place) {
                Ok(stream) => return Ok(Client::over(stream)),
                Err(e) => tried.push(format!("{}: {e}", place.display())),
            }
        }
        Err(format!(
            "no service answers; tried {}",
            tried.join(", then ")
        ))
    }

    /// # Errors
    ///
    /// When it is not given and there is no home folder.
    pub fn profiles(&self) -> Result<PathBuf, String> {
        let default = || folder(CONFIG.0, CONFIG.1).map(|f| f.join("profiles"));
        self.profiles
            .clone()
            .or_else(default)
            .ok_or_else(|| format!("{HOME} is not set: say --profiles FOLDER"))
    }

    /// # Errors
    ///
    /// When it is not given and there is no home folder.
    pub fn state(&self) -> Result<PathBuf, String> {
        self.state
            .clone()
            .or_else(|| folder(STATE.0, STATE.1))
            .ok_or_else(|| format!("{HOME} is not set: say --state FOLDER"))
    }
}

/// The options of `keyrx run`.
#[derive(Clone, Debug, Args, Serialize, Deserialize)]
pub struct RunOptions {
    /// A keyboard to use, by its exact name (see `keyrx devices`). Can be
    /// given several times.
    #[arg(long = "device", value_name = "NAME")]
    pub devices: Vec<String>,
    /// Use every keyboard.
    #[arg(long, conflicts_with = "devices")]
    pub all_keyboards: bool,
    /// How long a new profile stays without `keyrx profiles keep`.
    #[arg(long, value_name = "MS", default_value_t = 15_000)]
    pub trial_ms: u64,
    /// The watchdog ends a service that gives no sign of life for this long.
    #[arg(long, value_name = "MS", default_value_t = FREEZE_MS)]
    pub freeze_ms: u64,
    /// A run is good, and the crashes before it are forgotten, this long after
    /// its first key.
    #[arg(long, value_name = "MS", default_value_t = 60_000)]
    pub good_ms: u64,
    /// How long reading a profile may take.
    #[arg(long, value_name = "MS", default_value_t = 5_000)]
    pub load_ms: u64,
    /// Work although this program changes keys, too, by the name that `keyrx
    /// status` shows. Can be given several times.
    #[arg(long, value_name = "PROGRAM")]
    pub beside: Vec<String>,
    /// Allow recording although nothing tells when the screen is locked: for a
    /// computer without logind.
    #[arg(long)]
    pub record_without_logind: bool,
}

impl RunOptions {
    /// # Errors
    ///
    /// When it was not said which keyboards to use.
    pub fn choice(&self) -> Result<Choice, String> {
        Choice::from_options(&self.devices, self.all_keyboards).ok_or_else(|| {
            "say which keyboards to use: --device NAME (see `keyrx devices`) or --all-keyboards"
                .into()
        })
    }

    #[must_use]
    pub fn freeze(&self) -> Duration {
        Duration::from_millis(self.freeze_ms.max(40))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_try_the_given_place_only_or_the_installed_service_first() {
        let folders = |socket: Option<&str>| Folders {
            socket: socket.map(Into::into),
            profiles: None,
            state: None,
        };
        let installed = || Some(PathBuf::from("/run/keyrx-me/control.sock"));
        let given = PathBuf::from("/x/s");
        assert_eq!(folders(Some("/x/s")).sockets(installed()), Ok(vec![given]));
        let usual = folders(None).sockets(installed()).unwrap_or_default();
        assert_eq!(usual.first(), installed().as_ref());
        let by_hand = folders(None).socket().ok();
        assert_eq!(usual.get(1), by_hand.as_ref());
    }
}
