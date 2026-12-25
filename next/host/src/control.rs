//! The control socket: a Unix socket for this user only. There is no network.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use crate::answers::Answers;
use crate::orders::Order;
use crate::peer::program_of;
use crate::protocol::{Ask, Body, Fault, FaultKind, Reply, Request, LONGEST_LINE, VERSION};
use crate::say::say;

/// Programs connected at the same time. Each takes two threads, and the unit
/// allows 64 for everything.
const MOST: usize = 8;
/// A program that asks nothing for this long after it connected is cut off, or
/// a few of them would keep everybody else out.
const FIRST: Duration = Duration::from_secs(10);
/// When all places are taken there is one more, only for what the user needs
/// when something is wrong. Whoever has it keeps it for this long; then the
/// next one gets it.
const SPARE: Duration = Duration::from_millis(100);
/// Replies that wait for a program that does not read.
const WAITING: usize = 64;
/// A program that does not read for this long is cut off.
const PATIENCE: Duration = Duration::from_secs(5);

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

/// Answers every program that connects, on threads of their own.
///
/// # Errors
///
/// When the system gives no thread for it.
pub fn serve(listener: UnixListener, answers: Arc<Answers>) -> std::io::Result<()> {
    let (next, now) = (AtomicU64::new(1), Arc::new(AtomicUsize::new(0)));
    let mut spare = Spare::default();
    std::thread::Builder::new().spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                // Out of files, say. Not worth a busy loop.
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            if !is_me(&stream) {
                continue;
            }
            let stream = Arc::new(stream);
            let place = Place::take(&now).or_else(|| {
                spare.make_free();
                Place::take(&now)
            });
            let is_spare = place.is_none();
            if is_spare {
                spare.give_to(&stream);
            }
            let owner = next.fetch_add(1, Ordering::Relaxed);
            let answers = Arc::clone(&answers);
            let its = Arc::clone(&stream);
            let begun = std::thread::Builder::new().spawn(move || {
                let _place = place;
                if let Err(e) = connection(&its, owner, &answers, is_spare) {
                    say(&format!("a connection ended: {e}"));
                }
                // Whatever it had begun ends with it.
                answers.desk.give(Order::Gone(owner));
            });
            if begun.is_err() {
                refuse(&stream);
            }
        }
    })?;
    Ok(())
}

/// One of the few connections. It is free again when this is dropped, also if
/// no thread could be made for it.
struct Place(Arc<AtomicUsize>);

impl Place {
    fn take(now: &Arc<AtomicUsize>) -> Option<Self> {
        // Only one thread takes places.
        if now.load(Ordering::Acquire) >= MOST {
            return None;
        }
        now.fetch_add(1, Ordering::AcqRel);
        Some(Self(Arc::clone(now)))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// The one more: see [`SPARE`].
#[derive(Default)]
struct Spare(Option<(Weak<UnixStream>, Instant)>);

impl Spare {
    /// Whoever has it is cut off, after it had time to ask.
    fn make_free(&mut self) {
        while let Some(old) = self.0.as_ref().and_then(|(old, _)| old.upgrade()) {
            let since = self.0.as_ref().map(|(_, since)| since.elapsed());
            if since.is_none_or(|since| since >= SPARE) {
                let _ = old.shutdown(Shutdown::Both);
                break;
            }
            drop(old);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn give_to(&mut self, stream: &Arc<UnixStream>) {
        self.0 = Some((Arc::downgrade(stream), Instant::now()));
    }
}

/// What can be asked although too many programs are connected. Each of these
/// is answered at once and leaves nothing behind.
fn is_for_all(ask: &Ask) -> bool {
    matches!(
        ask,
        Ask::Status
            | Ask::Pause
            | Ask::Resume
            | Ask::Back
            | Ask::Lock
            | Ask::Stop
            | Ask::Record { on: false, .. }
    )
}

fn too_many() -> Fault {
    let message = format!(
        "too many programs are connected (at most {MOST}), so only status, pause, resume, \
         record off, lock and stop work"
    );
    Fault::new(FaultKind::Busy, message)
}

/// Says why, without waiting for a program that does not read.
fn refuse(mut stream: &UnixStream) {
    let body = Body::Error(Fault::new(FaultKind::Busy, "no thread can be made"));
    let (v, id) = (VERSION, 0);
    if let Ok(mut line) = serde_json::to_vec(&Reply { v, id, body }) {
        line.push(b'\n');
        let _ = stream.set_nonblocking(true);
        let _ = stream.write_all(&line);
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

/// Where the replies of one connection go. Another thread writes them, so the
/// key loop never waits for a program.
#[derive(Clone)]
pub struct Replies {
    out: SyncSender<Reply>,
    stream: Arc<UnixStream>,
    pub id: u64,
    /// See [`program_of`].
    pub program: Arc<str>,
}

impl Replies {
    /// From the key loop, which does not wait. A program with too many unread
    /// replies is cut off: with a part of the news it would show what is wrong.
    pub fn from_loop(&self, body: Body) {
        if self.out.try_send(self.reply(body)).is_err() {
            let _ = self.stream.shutdown(Shutdown::Both);
        }
    }

    fn reply(&self, body: Body) -> Reply {
        let (v, id) = (VERSION, self.id);
        Reply { v, id, body }
    }
}

/// How a connection ends without anything being wrong here.
const ENDS: [ErrorKind; 3] = [
    ErrorKind::ConnectionReset,
    ErrorKind::WouldBlock,
    ErrorKind::TimedOut,
];

fn connection(
    stream: &Arc<UnixStream>,
    owner: u64,
    answers: &Answers,
    is_spare: bool,
) -> std::io::Result<()> {
    let (out, replies) = sync_channel(WAITING);
    stream.set_write_timeout(Some(PATIENCE))?;
    stream.set_read_timeout(Some(FIRST))?;
    let writer = Arc::clone(stream);
    std::thread::Builder::new().spawn(move || write(&writer, &replies))?;
    let program: Arc<str> = program_of(stream).into();
    let mut lines = BufReader::new(&**stream);
    loop {
        let mut line = Vec::new();
        let longest = LONGEST_LINE as u64 + 1;
        let read = lines.by_ref().take(longest).read_until(b'\n', &mut line);
        match read {
            Ok(0) => return Ok(()),
            Ok(_) if line.ends_with(b"\n") => {}
            // A closed connection in the middle of a line, or a line too long.
            Ok(_) => return Ok(()),
            Err(e) if ENDS.contains(&e.kind()) => return Ok(()),
            Err(e) => return Err(e),
        }
        // It asked something, so it may stay for as long as it likes.
        if !is_spare {
            stream.set_read_timeout(None)?;
        }
        let (id, request) = understand(&line);
        let replies = Replies {
            out: out.clone(),
            stream: Arc::clone(stream),
            id,
            program: Arc::clone(&program),
        };
        let allowed = |r: Request| {
            let may = !is_spare || is_for_all(&r.ask);
            may.then_some(r.ask).ok_or_else(too_many)
        };
        let asked = request.and_then(allowed);
        let body = match asked.and_then(|ask| answers.to(ask, owner, &replies)) {
            Ok(Some(answer)) => Body::Ok(answer),
            // It comes from the loop.
            Ok(None) => continue,
            Err(fault) => Body::Error(fault),
        };
        if out.send(replies.reply(body)).is_err() {
            return Ok(());
        }
    }
}

fn understand(line: &[u8]) -> (u64, Result<Request, Fault>) {
    // The version comes first: a later one may ask for unknown things.
    #[derive(serde::Deserialize)]
    struct Head {
        v: u32,
        #[serde(default)]
        id: u64,
    }
    let not = |e: serde_json::Error| Fault::new(FaultKind::NotUnderstood, e.to_string());
    let head: Head = match serde_json::from_slice(line) {
        Ok(head) => head,
        Err(e) => return (0, Err(not(e))),
    };
    if head.v != VERSION {
        let message = format!("this service speaks version {VERSION}");
        let fault = Fault::new(FaultKind::OtherVersion, message);
        return (head.id, Err(fault));
    }
    (head.id, serde_json::from_slice(line).map_err(not))
}

fn write(mut stream: &UnixStream, replies: &Receiver<Reply>) {
    for reply in replies {
        let Ok(mut line) = serde_json::to_vec(&reply) else {
            continue;
        };
        line.push(b'\n');
        if stream.write_all(&line).is_err() {
            break;
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
}
