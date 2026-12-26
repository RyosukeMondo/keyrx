//! The [`Platform`] of Linux: signals, pipes and a Unix socket. The backend for
//! macOS takes most of it from here and brings what is different there.

mod beat;
mod notify;
mod peer;
mod socket;

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;

use crate::beat::Beat;
use crate::platform::{Listener, Platform, Stop, Stream};
use notify::Notify;

pub use peer::{program_of, Processes};
pub use socket::{accept, connect, open};

/// Whoever started the service, if that is systemd.
static MANAGER: LazyLock<Notify> = LazyLock::new(Notify::from_environment);

#[derive(Clone, Copy, Debug)]
pub struct Unix;

impl Platform for Unix {
    fn usual_socket(&self) -> Option<PathBuf> {
        None
    }

    /// As `RuntimeDirectory` of `next/os-linux/system/keyrx@.service` says.
    #[cfg(target_os = "linux")]
    fn installed_socket(&self) -> Option<PathBuf> {
        let me = nix::unistd::User::from_uid(nix::unistd::geteuid()).ok()??;
        Some(format!("/run/keyrx-{}/control.sock", me.name).into())
    }

    fn listen(&self, at: &Path) -> Result<Box<dyn Listener>, String> {
        Ok(Box::new(open(at)?))
    }

    fn connect(&self, at: &Path) -> std::io::Result<Arc<dyn Stream>> {
        Ok(Arc::new(connect(at)?))
    }

    fn when_asked_to_stop(&self, stop: Stop) -> std::io::Result<()> {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
        let (read, write) = UnixStream::pair()?;
        for signal in [SIGTERM, SIGINT, SIGHUP, SIGQUIT] {
            signal_hook::low_level::pipe::register(signal, write.try_clone()?)?;
        }
        std::thread::Builder::new().spawn(move || {
            while read.read(&mut [0; 16]).is_ok_and(|n| n > 0) {
                stop();
            }
        })?;
        Ok(())
    }

    fn beat(&self, freeze: Duration) -> std::io::Result<Box<dyn Beat>> {
        Ok(Box::new(beat::Pipe::to_watchdog(freeze)?))
    }

    fn starting(&self, worker: &mut Command) {
        // Read here, before a worker could be told apart from this process.
        LazyLock::force(&MANAGER);
        worker.env_remove("NOTIFY_SOCKET");
    }

    fn ask_to_stop(&self, worker: &Child) {
        MANAGER.say("STOPPING=1");
        if let Ok(pid) = i32::try_from(worker.id()) {
            // If it is gone already, the pipe says so.
            let _ = kill(Pid::from_raw(pid), Signal::SIGTERM);
        }
    }

    fn watching(&self) {
        MANAGER.say("READY=1\nWATCHDOG=1");
    }

    /// The kernel gives the keyboards back and releases what was down.
    fn cleared(&self) {}

    fn at_sign_in(&self, _: Option<bool>) -> Result<bool, String> {
        Err("systemd starts the service: see next/os-linux/system/README.md".into())
    }

    fn end_at_once(&self) -> ! {
        std::process::abort()
    }
}
