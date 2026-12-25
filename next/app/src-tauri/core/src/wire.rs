//! The bytes to and from the service: a socket on Linux, a pipe of this user
//! on Windows. Everything above is the same.

use std::io::{Read, Result, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[cfg(windows)]
use keyrx_host::platform::Stream;
#[cfg(unix)]
use std::os::unix::net::UnixStream;

/// Clones are the same connection, so one thread can read and one write.
#[derive(Clone)]
pub struct Wire(
    #[cfg(unix)] Arc<UnixStream>,
    #[cfg(windows)] Arc<keyrx_os_windows::windows::pipe::Pipe>,
);

impl Wire {
    /// `patience`: how long one write may take.
    #[cfg(unix)]
    pub fn connect(to: &Path, patience: Duration) -> Result<Self> {
        let stream = UnixStream::connect(to)?;
        stream.set_write_timeout(Some(patience))?;
        Ok(Self(Arc::new(stream)))
    }

    /// `patience`: how long one write may take. Refuses a pipe that was made
    /// by somebody else.
    #[cfg(windows)]
    pub fn connect(to: &Path, patience: Duration) -> Result<Self> {
        let pipe = keyrx_os_windows::windows::pipe::connect(to)?;
        pipe.write_within(patience)?;
        Ok(Self(Arc::new(pipe)))
    }

    /// Ends it for both directions and all clones.
    pub fn close(&self) {
        #[cfg(unix)]
        let _ = self.0.shutdown(std::net::Shutdown::Both);
        #[cfg(windows)]
        self.0.close();
    }
}

impl Read for Wire {
    fn read(&mut self, into: &mut [u8]) -> Result<usize> {
        #[cfg(unix)]
        return (&*self.0).read(into);
        #[cfg(windows)]
        return self.0.read(into);
    }
}

impl Write for Wire {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        #[cfg(unix)]
        return (&*self.0).write(bytes);
        #[cfg(windows)]
        return self.0.write(bytes);
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
