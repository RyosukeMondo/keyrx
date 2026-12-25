//! Two keyrx must not use the same keyboard.
//!
//! The lock is for the name of a keyboard, not for its device file: that one
//! goes when the keyboard is pulled out, and whoever was faster would have it
//! afterwards. With `--device` a service is told names, so two keyboards with
//! the same name could not be shared out between two services anyway.
//!
//! All locks are on bytes of `/dev/uinput`, one for each name. It is the same
//! file for every user of the computer, only those who may use keyrx can open
//! it, and nothing is written. The kernel drops the locks with the process.

use std::fs::{File, OpenOptions};
use std::io::Result;

use nix::errno::Errno;
use nix::fcntl::{fcntl, FcntlArg};
use nix::libc::{flock, F_WRLCK, SEEK_SET};
use std::os::fd::AsRawFd;

const FILE: &str = "/dev/uinput";

pub struct Claims(File);

/// FNV-1a. Two names of one computer with the same byte: one in 10^18.
fn byte_of(name: &str) -> i64 {
    let step = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325, step);
    // Offsets are signed.
    (hash >> 2).cast_signed()
}

impl Claims {
    pub fn open() -> Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(FILE)?;
        Ok(Self(file))
    }

    /// `false` if another process has it. Asking for one's own again is fine.
    pub fn claim(&self, name: &str) -> Result<bool> {
        let lock = flock {
            l_type: F_WRLCK as i16,
            l_whence: SEEK_SET as i16,
            l_start: byte_of(name),
            l_len: 1,
            l_pid: 0,
        };
        match fcntl(self.0.as_raw_fd(), FcntlArg::F_OFD_SETLK(&lock)) {
            Ok(_) => Ok(true),
            Err(Errno::EAGAIN | Errno::EACCES) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
}
