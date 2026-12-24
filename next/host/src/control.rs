//! The control socket: a Unix socket for this user only. There is no network.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::Duration;

use crate::answers::Answers;
use crate::orders::Order;
use crate::protocol::{Body, Fault, FaultKind, Reply, Request, LONGEST_LINE, VERSION};
use crate::supervise::say;

/// Programs connected at the same time.
const MOST: usize = 32;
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
        if UnixStream::connect(path).is_ok() {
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
pub fn serve(listener: UnixListener, answers: Arc<Answers>) {
    let (next, now) = (AtomicU64::new(1), Arc::new(AtomicUsize::new(0)));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                // Out of files, say. Not worth a busy loop.
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            if !is_me(&stream) || now.load(Ordering::Acquire) >= MOST {
                continue;
            }
            let owner = next.fetch_add(1, Ordering::Relaxed);
            now.fetch_add(1, Ordering::AcqRel);
            let (answers, now) = (Arc::clone(&answers), Arc::clone(&now));
            std::thread::spawn(move || {
                if let Err(e) = connection(&stream, owner, &answers) {
                    say(&format!("a connection ended: {e}"));
                }
                // Whatever it had begun ends with it.
                answers.desk.give(Order::Gone(owner));
                now.fetch_sub(1, Ordering::AcqRel);
            });
        }
    });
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
    pub id: u64,
}

impl Replies {
    /// From the key loop: a program with too many unread replies misses it.
    pub fn from_loop(&self, body: Body) {
        let _ = self.out.try_send(self.reply(body));
    }

    fn reply(&self, body: Body) -> Reply {
        let (v, id) = (VERSION, self.id);
        Reply { v, id, body }
    }
}

fn connection(stream: &UnixStream, owner: u64, answers: &Answers) -> std::io::Result<()> {
    let (out, replies) = sync_channel(WAITING);
    let writer = stream.try_clone()?;
    writer.set_write_timeout(Some(PATIENCE))?;
    std::thread::spawn(move || write(writer, &replies));
    let mut lines = BufReader::new(stream);
    loop {
        let mut line = Vec::new();
        let longest = LONGEST_LINE as u64 + 1;
        let read = lines.by_ref().take(longest).read_until(b'\n', &mut line);
        match read {
            Ok(0) => return Ok(()),
            Ok(_) if line.ends_with(b"\n") => {}
            // A closed connection in the middle of a line, or a line too long.
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => return Ok(()),
            Err(e) => return Err(e),
        }
        let (id, request) = understand(&line);
        let replies = Replies {
            out: out.clone(),
            id,
        };
        let body = match request.and_then(|r| answers.to(r.ask, owner, &replies)) {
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

fn write(mut stream: UnixStream, replies: &Receiver<Reply>) {
    for reply in replies {
        let Ok(mut line) = serde_json::to_vec(&reply) else {
            continue;
        };
        line.push(b'\n');
        if stream.write_all(&line).is_err() {
            break;
        }
    }
    let _ = stream.shutdown(std::net::Shutdown::Both);
}
