//! The other end of the control socket, for the CLI and the app.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use crate::protocol::{Ask, Reply, Request, VERSION};

/// One connection. Closing it ends a trial it began.
pub struct Client {
    stream: BufReader<UnixStream>,
    id: u64,
}

impl Client {
    /// # Errors
    ///
    /// When no service listens there.
    pub fn connect(socket: &Path) -> std::io::Result<Self> {
        let stream = BufReader::new(UnixStream::connect(socket)?);
        Ok(Self { stream, id: 0 })
    }

    /// The same connection once more: one of the two asks, the other hears.
    ///
    /// # Errors
    ///
    /// When there are too many open files.
    pub fn twin(&self) -> std::io::Result<Self> {
        let stream = BufReader::new(self.stream.get_ref().try_clone()?);
        let id = self.id;
        Ok(Self { stream, id })
    }

    /// The id that the next request will have.
    #[must_use]
    pub const fn next_id(&self) -> u64 {
        self.id + 1
    }

    /// Asks without waiting. Returns the id of the request.
    ///
    /// # Errors
    ///
    /// When the connection is broken.
    pub fn say(&mut self, ask: Ask) -> std::io::Result<u64> {
        self.id += 1;
        let (v, id) = (VERSION, self.id);
        let mut line = serde_json::to_vec(&Request { v, id, ask })?;
        line.push(b'\n');
        self.stream.get_mut().write_all(&line)?;
        Ok(id)
    }

    /// The next line from the service. With a limit, waiting longer is an
    /// error.
    ///
    /// # Errors
    ///
    /// When the connection is broken or closed.
    pub fn hear(&mut self, within: Option<Duration>) -> std::io::Result<Reply> {
        self.stream.get_mut().set_read_timeout(within)?;
        let mut line = String::new();
        if self.stream.read_line(&mut line)? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        Ok(serde_json::from_str(&line)?)
    }

    /// Asks and waits for the first answer.
    ///
    /// # Errors
    ///
    /// When the connection is broken or nothing comes for ten seconds.
    pub fn ask(&mut self, ask: Ask) -> std::io::Result<Reply> {
        let id = self.say(ask)?;
        loop {
            let reply = self.hear(Some(Duration::from_secs(10)))?;
            if reply.id == id || reply.id == 0 {
                return Ok(reply);
            }
        }
    }
}
