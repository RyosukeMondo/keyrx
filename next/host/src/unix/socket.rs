//! The control socket: a Unix socket for this user only. There is no network.

use std::io::{ErrorKind, Read, Result as IoResult, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::peer::{program_of, Proc};
use crate::platform::{Listener, Stream};

/// Opens the socket. Only this user can reach it.
///
/// # Errors
///
/// When another service uses it, or it cannot be made.
pub fn open(path: &Path) -> Result<UnixListener, String> {
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(folder) = path.parent().filter(|f| !f.exists()) {
        let mut make = std::fs::DirBuilder::new();
        make.recursive(true).mode(0o700);
        make.create(folder).map_err(said)?;
    }
    if path.exists() {
        // One that was killed this moment may still be there.
        let mut tries = 20;
        while UnixStream::connect(path).is_ok() && tries > 0 {
            std::thread::sleep(Duration::from_millis(50));
            tries -= 1;
        }
        if tries == 0 {
            return Err(format!("{}: another service uses it", path.display()));
        }
        // Left over from one that was killed.
        std::fs::remove_file(path).map_err(said)?;
    }
    // Under another name until its rights are right.
    let new = path.with_extension("new");
    let _ = std::fs::remove_file(&new);
    let listener = UnixListener::bind(&new).map_err(said)?;
    let only_me = std::fs::Permissions::from_mode(0o600);
    std::fs::set_permissions(&new, only_me).map_err(said)?;
    std::fs::rename(&new, path).map_err(said)?;
    Ok(listener)
}

/// Connects to the service of this user, and to nobody else who is there.
///
/// # Errors
///
/// When nobody listens there, or another user does.
pub fn connect(path: &Path) -> IoResult<UnixStream> {
    let stream = UnixStream::connect(path)?;
    if is_me(&stream) {
        return Ok(stream);
    }
    let why = "a program of another user listens there";
    Err(std::io::Error::new(ErrorKind::PermissionDenied, why))
}

/// Waits for the next program. `None`: it was not one of this user.
///
/// # Errors
///
/// When there is no connection now.
pub fn accept(listener: &UnixListener) -> IoResult<Option<UnixStream>> {
    let (stream, _) = listener.accept()?;
    Ok(is_me(&stream).then_some(stream))
}

impl Listener for UnixListener {
    fn accept(&self) -> IoResult<Option<Arc<dyn Stream>>> {
        Ok(accept(self)?.map(|stream| Arc::new(stream) as Arc<dyn Stream>))
    }
}

impl Stream for UnixStream {
    fn read(&self, into: &mut [u8]) -> IoResult<usize> {
        let mut this = self;
        Read::read(&mut this, into)
    }

    fn write(&self, bytes: &[u8]) -> IoResult<usize> {
        let mut this = self;
        Write::write(&mut this, bytes)
    }

    fn read_within(&self, limit: Option<Duration>) -> IoResult<()> {
        limit_of_the_living(self.set_read_timeout(limit))
    }

    fn write_within(&self, limit: Duration) -> IoResult<()> {
        limit_of_the_living(self.set_write_timeout(Some(limit)))
    }

    fn close(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }

    fn program(&self) -> String {
        program_of(self, &Proc)
    }
}

/// macOS takes no limit once the other side has closed (`EINVAL`), although there
/// may be more to read. Nothing waits then, so none is needed.
fn limit_of_the_living(set: IoResult<()>) -> IoResult<()> {
    match set {
        Err(e) if cfg!(target_os = "macos") && e.raw_os_error() == Some(nix::libc::EINVAL) => {
            Ok(())
        }
        other => other,
    }
}

/// The rights of the file already say so; this holds if somebody changes them.
fn is_me(stream: &UnixStream) -> bool {
    peer(stream).is_ok_and(|uid| uid == nix::unistd::geteuid().as_raw())
}

#[cfg(target_os = "linux")]
fn peer(stream: &UnixStream) -> nix::Result<u32> {
    use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};
    Ok(getsockopt(stream, PeerCredentials)?.uid())
}

#[cfg(not(target_os = "linux"))]
fn peer(stream: &UnixStream) -> nix::Result<u32> {
    Ok(nix::unistd::getpeereid(stream)?.0.as_raw())
}
