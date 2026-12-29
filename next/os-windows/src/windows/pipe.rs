//! The control socket as a named pipe.
//!
//! - It can be opened with the sign-in of this user only: not by other users,
//!   other sign-ins, services, sandboxed programs or programs of low trust.
//! - Nobody can reach it over the network.
//! - The name is taken once. If another program has it, the service does not
//!   start; and a client looks who made the pipe, and with how much trust,
//!   before it says anything.

use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use keyrx_host::platform::{Listener, Stream};
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, GENERIC_READ, GENERIC_WRITE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
    OPEN_EXISTING, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientSessionId, WaitNamedPipeW,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, ResetEvent, SetEvent, WaitForMultipleObjects, INFINITE,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::user::{attributes, me, owner, trust, Me, Rights, ORDINARY};
use super::{last_error, wide, Handle};

const BUFFER: u32 = 64 * 1024;
/// A service that was ended this moment may still have the name.
const TRIES: u32 = 20;
const TRY_AGAIN: Duration = Duration::from_millis(50);

/// Where the service of this user listens in this session.
///
/// # Errors
///
/// When Windows does not say who this is.
pub fn usual_name() -> Result<PathBuf> {
    let Me { user, session, .. } = me()?;
    Ok(format!(r"\\.\pipe\keyrx-next-{session}-{user}").into())
}

fn event() -> Result<Handle> {
    // SAFETY: an event without a name, reset by hand.
    Handle::new(unsafe { CreateEventW(null(), 1, 0, null()) })
}

/// Reading or writing: one at a time in each direction.
struct Way {
    done: Handle,
    within: Option<Duration>,
}

impl Way {
    fn new() -> Result<Mutex<Self>> {
        let done = event()?;
        let within = None;
        Ok(Mutex::new(Self { done, within }))
    }
}

fn lock(way: &Mutex<Way>) -> MutexGuard<'_, Way> {
    way.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One end of a connection.
pub struct Pipe {
    pipe: Handle,
    /// Set for good when this side closes it.
    closed: Handle,
    reading: Mutex<Way>,
    writing: Mutex<Way>,
}

/// What became of something that takes time.
enum Took {
    Bytes(usize),
    Failed(u32),
    TooLong,
    Closed,
}

impl Pipe {
    fn new(pipe: Handle) -> Result<Self> {
        Ok(Self {
            pipe,
            closed: event()?,
            reading: Way::new()?,
            writing: Way::new()?,
        })
    }

    /// Runs `start`, which gives Windows something to do with this pipe, and
    /// waits for its end.
    fn wait(&self, way: &Way, start: impl FnOnce(*mut OVERLAPPED) -> i32) -> Took {
        // SAFETY: `job` stays where it is until Windows is done with it: every
        // way out of here first waits for `GetOverlappedResult`.
        unsafe {
            ResetEvent(way.done.raw());
            let mut job: OVERLAPPED = std::mem::zeroed();
            job.hEvent = way.done.raw();
            if start(&mut job) == 0 {
                let error = last_error();
                if error != ERROR_IO_PENDING {
                    return Took::Failed(error);
                }
            }
            let most = way.within.map_or(INFINITE, |limit| {
                u32::try_from(limit.as_millis()).unwrap_or(INFINITE - 1)
            });
            let both = [way.done.raw(), self.closed.raw()];
            let ended = WaitForMultipleObjects(2, both.as_ptr(), 0, most);
            if ended != WAIT_OBJECT_0 {
                CancelIoEx(self.pipe.raw(), &job);
            }
            let mut bytes = 0;
            let done = GetOverlappedResult(self.pipe.raw(), &job, &mut bytes, 1);
            match (done != 0, ended) {
                // It can be done in the moment it is given up.
                (true, _) => Took::Bytes(bytes as usize),
                (false, WAIT_OBJECT_0) => Took::Failed(last_error()),
                (false, one) if one == WAIT_OBJECT_0 + 1 => Took::Closed,
                (false, _) => Took::TooLong,
            }
        }
    }

    fn is_closed(&self) -> bool {
        // SAFETY: only looks at an event of this process.
        unsafe { WaitForMultipleObjects(1, &self.closed.raw(), 0, 0) == WAIT_OBJECT_0 }
    }
}

fn length(bytes: usize) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

fn is(error: &Error, number: u32) -> bool {
    error.raw_os_error() == Some(number.cast_signed())
}

/// Whoever has the name can have said that one pipe is enough: then Windows
/// says "busy" and not "denied".
fn taken(error: &Error) -> bool {
    is(error, ERROR_ACCESS_DENIED) || is(error, ERROR_PIPE_BUSY)
}

fn failed(error: u32) -> Error {
    match error {
        ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED | ERROR_NO_DATA => {
            ErrorKind::BrokenPipe.into()
        }
        error => Error::from_raw_os_error(error.cast_signed()),
    }
}

impl Stream for Pipe {
    fn read(&self, into: &mut [u8]) -> Result<usize> {
        let way = lock(&self.reading);
        if self.is_closed() {
            return Ok(0);
        }
        let (buffer, room) = (into.as_mut_ptr(), length(into.len()));
        // SAFETY: the buffer is borrowed until `wait` returns.
        let start = |job| unsafe { ReadFile(self.pipe.raw(), buffer, room, null_mut(), job) };
        match self.wait(&way, start) {
            Took::Bytes(bytes) => Ok(bytes),
            Took::Closed => Ok(0),
            Took::TooLong => Err(ErrorKind::TimedOut.into()),
            Took::Failed(error) => match failed(error) {
                e if e.kind() == ErrorKind::BrokenPipe => Ok(0),
                e => Err(e),
            },
        }
    }

    fn write(&self, bytes: &[u8]) -> Result<usize> {
        let way = lock(&self.writing);
        if self.is_closed() {
            return Err(ErrorKind::BrokenPipe.into());
        }
        let (from, count) = (bytes.as_ptr(), length(bytes.len()));
        // SAFETY: the bytes are borrowed until `wait` returns.
        let start = |job| unsafe { WriteFile(self.pipe.raw(), from, count, null_mut(), job) };
        match self.wait(&way, start) {
            Took::Bytes(bytes) => Ok(bytes),
            Took::Closed => Err(ErrorKind::BrokenPipe.into()),
            Took::TooLong => Err(ErrorKind::TimedOut.into()),
            Took::Failed(error) => Err(failed(error)),
        }
    }

    /// Counts from the next read.
    fn read_within(&self, limit: Option<Duration>) -> Result<()> {
        lock(&self.reading).within = limit;
        Ok(())
    }

    fn write_within(&self, limit: Duration) -> Result<()> {
        lock(&self.writing).within = Some(limit);
        Ok(())
    }

    /// The other side sees it when the last one here lets go of the pipe. It
    /// can still read what was written before.
    fn close(&self) {
        // SAFETY: an event of this process.
        unsafe { SetEvent(self.closed.raw()) };
    }
}

pub struct Door {
    name: Vec<u16>,
    rights: Rights,
    session: u32,
    /// Ready for the next program, so that the name is never free.
    next: Mutex<Option<Pipe>>,
}

impl Door {
    /// # Errors
    ///
    /// When somebody has the name already. `raised`: this service has the rights
    /// of an administrator, so only programs that have them, too, may command it.
    pub fn open(at: &Path, raised: bool) -> std::result::Result<Self, String> {
        let said = |e: Error| format!("{}: {e}", at.display());
        let Me {
            user,
            sign_in,
            session,
        } = me().map_err(said)?;
        // Owner: the user. All rights for this sign-in, none for anybody else,
        // and nothing for programs of lower trust, not even reading.
        let trust = if raised { "HI" } else { "ME" };
        let rights = format!("O:{user}D:P(A;;GA;;;{sign_in})S:(ML;;NWNRNX;;;{trust})");
        let mut door = Self {
            name: wide(&at.display().to_string()),
            rights: Rights::of(&rights).map_err(said)?,
            session,
            next: Mutex::new(None),
        };
        let mut tries = 0;
        let first = loop {
            match door.instance(true) {
                Err(e) if taken(&e) && tries < TRIES => {
                    tries += 1;
                    std::thread::sleep(TRY_AGAIN);
                }
                Err(e) if taken(&e) => {
                    let at = at.display();
                    return Err(format!("{at}: another service or program uses it"));
                }
                other => break other.map_err(said)?,
            }
        };
        door.next = Mutex::new(Some(first));
        Ok(door)
    }

    fn instance(&self, first: bool) -> Result<Pipe> {
        let only = if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
        let kind = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        // SAFETY: name and rights live until the call returns.
        let pipe = unsafe {
            CreateNamedPipeW(
                self.name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | only,
                kind,
                PIPE_UNLIMITED_INSTANCES,
                BUFFER,
                BUFFER,
                0,
                &attributes(&self.rights),
            )
        };
        Pipe::new(Handle::new(pipe)?)
    }

    /// The rights of the pipe already say so; this holds if they are wrong.
    fn is_ours(&self, pipe: &Pipe) -> bool {
        let mut session = 0;
        // SAFETY: only asks for a number.
        let done = unsafe { GetNamedPipeClientSessionId(pipe.pipe.raw(), &mut session) };
        done != 0 && session == self.session
    }
}

impl Listener for Door {
    fn accept(&self) -> Result<Option<Arc<dyn Stream>>> {
        let mut next = self.next.lock().unwrap_or_else(PoisonError::into_inner);
        let pipe = match next.take() {
            Some(pipe) => pipe,
            None => self.instance(false)?,
        };
        let way = lock(&pipe.reading);
        // SAFETY: the pipe lives until `wait` returns.
        let start = |job| unsafe { ConnectNamedPipe(pipe.pipe.raw(), job) };
        let connected = pipe.wait(&way, start);
        drop(way);
        *next = self.instance(false).ok();
        match connected {
            Took::Bytes(_) | Took::Failed(ERROR_PIPE_CONNECTED) => {}
            Took::Failed(error) => return Err(failed(error)),
            Took::Closed | Took::TooLong => return Ok(None),
        }
        if !self.is_ours(&pipe) {
            return Ok(None);
        }
        Ok(Some(Arc::new(pipe)))
    }
}

/// # Errors
///
/// When no service listens there, or it is not one of this user.
pub fn connect(at: &Path) -> Result<Pipe> {
    const PATIENCE: Duration = Duration::from_secs(2);
    let name = wide(&at.display().to_string());
    // The service cannot act in the name of whoever connects.
    let how = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
    let start = Instant::now();
    let pipe = loop {
        // SAFETY: the name ends with zero and lives until the calls return.
        unsafe {
            let access = GENERIC_READ | GENERIC_WRITE;
            let pipe = CreateFileW(
                name.as_ptr(),
                access,
                0,
                null(),
                OPEN_EXISTING,
                how,
                null_mut(),
            );
            match Handle::new(pipe) {
                Ok(pipe) => break pipe,
                Err(e) if is(&e, ERROR_PIPE_BUSY) && start.elapsed() < PATIENCE => {
                    WaitNamedPipeW(name.as_ptr(), 100);
                }
                Err(e) => return Err(e),
            }
        }
    };
    if owner(&pipe)? != me()?.user {
        let message = "the pipe was made by somebody else";
        return Err(Error::new(ErrorKind::PermissionDenied, message));
    }
    // A sandboxed program of this user would be the same owner.
    if trust(&pipe)? < ORDINARY {
        let message = "the pipe was made by a program of lower trust";
        return Err(Error::new(ErrorKind::PermissionDenied, message));
    }
    Pipe::new(pipe)
}
