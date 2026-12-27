//! The sign of life on a pipe: one or two bytes in every round.

use std::fs::File;
use std::io::{ErrorKind, Write};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::time::Duration;

use keyrx_engine::Micros;
use nix::fcntl::{fcntl, FcntlArg, OFlag};

use crate::beat::{letters, Beat, Sign};

/// Unread bytes that mean: the watchdog does not run. That is five times the
/// limit after which it would have ended this process.
#[cfg(target_os = "linux")]
const UNREAD: u64 = 40;

/// Writes to the pipe of the watchdog.
pub struct Pipe {
    pipe: File,
    every: Micros,
    next: Micros,
    said: Option<Sign>,
}

impl Pipe {
    /// The standard output of this process.
    pub fn to_watchdog(freeze: Duration) -> std::io::Result<Self> {
        Self::new(std::io::stdout().as_fd().try_clone_to_owned()?, freeze)
    }

    /// It must not block: a watchdog that is stopped itself would freeze the
    /// keys.
    fn new(pipe: OwnedFd, freeze: Duration) -> std::io::Result<Self> {
        let pipe = File::from(pipe);
        let flags = OFlag::from_bits_retain(fcntl(pipe.as_raw_fd(), FcntlArg::F_GETFL)?);
        let flags = flags | OFlag::O_NONBLOCK;
        fcntl(pipe.as_raw_fd(), FcntlArg::F_SETFL(flags))?;
        Ok(Self {
            pipe,
            every: Micros::try_from(freeze.as_micros() / 4).unwrap_or(Micros::MAX),
            next: 0,
            said: None,
        })
    }

    /// A stopped watchdog (`SIGSTOP`) would not notice if this process froze.
    #[cfg(target_os = "linux")]
    fn is_read(&self) -> bool {
        rustix::io::ioctl_fionread(&self.pipe).is_ok_and(|unread| unread < UNREAD)
    }

    /// Other systems do not tell the writer how much waits in a pipe (macOS says
    /// 0): their backend has to notice a stopped watchdog in another way.
    #[cfg(not(target_os = "linux"))]
    #[allow(clippy::unused_self)]
    fn is_read(&self) -> bool {
        true
    }
}

impl Beat for Pipe {
    fn beat(&mut self, now: Micros, sign: Sign) -> bool {
        if now < self.next && self.said == Some(sign) {
            return true;
        }
        self.next = now.saturating_add(self.every);
        match self.pipe.write(&letters(sign)) {
            Ok(1..) => {
                self.said = Some(sign);
                self.is_read()
            }
            Ok(0) => false,
            Err(e) if e.kind() == ErrorKind::Interrupted => true,
            Err(_) => false,
        }
    }

    fn next(&self) -> Micros {
        self.next
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    #[cfg(target_os = "linux")]
    use {crate::trial::Block, std::io::Read};

    #[test]
    fn a_watchdog_that_does_not_read_never_stops_the_keys() {
        let (read, write) = nix::unistd::pipe().unwrap();
        let (done, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // It starts full, as if nobody had read for hours.
            let mut fill = File::from(write.try_clone().unwrap());
            let mut pipe = Pipe::new(write, Duration::from_secs(2)).unwrap();
            while fill.write(&[b'.'; 512]).is_ok() {}
            let _ = done.send(pipe.beat(0, Sign::default()));
        });
        let goes_on = result.recv_timeout(Duration::from_secs(5));
        assert_eq!(goes_on, Ok(false), "it does not wait, and the loop ends");
        drop(read);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn it_goes_on_while_somebody_reads() {
        let (read, write) = nix::unistd::pipe().unwrap();
        let mut pipe = Pipe::new(write, Duration::from_secs(2)).unwrap();
        let beats = (0..100).take_while(|i| pipe.beat(i * 500_000, Sign::default()));
        assert_eq!(beats.count(), 19, "five limits without a reader");
        let mut read = File::from(read);
        let _ = read.read(&mut [0; 100]).unwrap();
        assert!(pipe.beat(60_000_000, Sign::default()));
        let sign = Sign {
            used: true,
            block: Some(Block::Emergency),
            ..Sign::default()
        };
        assert!(pipe.beat(60_000_001, sign), "a change is said at once");
    }
}
