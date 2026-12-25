//! Answers the programs of this user that connect. There is no network.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use crate::answers::Answers;
use crate::orders::Order;
use crate::platform::{Line, Listener, Stream};
use crate::protocol::{Ask, Body, Fault, FaultKind, Reply, Request, LONGEST_LINE, VERSION};
use crate::say::say;
#[cfg(unix)]
pub use crate::unix::open;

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

/// Answers every program that connects, on threads of their own.
///
/// # Errors
///
/// When the system gives no thread for it.
pub fn serve(listener: impl Listener + 'static, answers: Arc<Answers>) -> std::io::Result<()> {
    let (next, now) = (AtomicU64::new(1), Arc::new(AtomicUsize::new(0)));
    let mut spare = Spare::default();
    std::thread::Builder::new().spawn(move || {
        loop {
            let stream = match listener.accept() {
                Ok(Some(stream)) => stream,
                Ok(None) => continue,
                Err(_) => {
                    // Out of files, say. Not worth a busy loop.
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
            };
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
struct Spare(Option<(Weak<dyn Stream>, Instant)>);

impl Spare {
    /// Whoever has it is cut off, after it had time to ask.
    fn make_free(&mut self) {
        while let Some(old) = self.0.as_ref().and_then(|(old, _)| old.upgrade()) {
            let since = self.0.as_ref().map(|(_, since)| since.elapsed());
            if since.is_none_or(|since| since >= SPARE) {
                old.close();
                break;
            }
            drop(old);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn give_to(&mut self, stream: &Arc<dyn Stream>) {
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
fn refuse(stream: &Arc<dyn Stream>) {
    let body = Body::Error(Fault::new(FaultKind::Busy, "no thread can be made"));
    let (v, id) = (VERSION, 0);
    if let Ok(mut line) = serde_json::to_vec(&Reply { v, id, body }) {
        line.push(b'\n');
        let _ = stream.write_within(Duration::from_millis(10));
        let _ = Line(Arc::clone(stream)).write_all(&line);
        stream.close();
    }
}

/// Where the replies of one connection go. Another thread writes them, so the
/// key loop never waits for a program.
#[derive(Clone)]
pub struct Replies {
    out: SyncSender<Reply>,
    stream: Arc<dyn Stream>,
    pub id: u64,
    /// See [`Stream::program`].
    pub program: Arc<str>,
}

impl Replies {
    /// From the key loop, which does not wait. A program with too many unread
    /// replies is cut off: with a part of the news it would show what is wrong.
    pub fn from_loop(&self, body: Body) {
        if self.out.try_send(self.reply(body)).is_err() {
            self.stream.close();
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
    stream: &Arc<dyn Stream>,
    owner: u64,
    answers: &Answers,
    is_spare: bool,
) -> std::io::Result<()> {
    let (out, replies) = sync_channel(WAITING);
    stream.write_within(PATIENCE)?;
    stream.read_within(Some(FIRST))?;
    let writer = Arc::clone(stream);
    std::thread::Builder::new().spawn(move || write(writer, &replies))?;
    let program: Arc<str> = stream.program().into();
    let mut lines = BufReader::new(Line(Arc::clone(stream)));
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
            stream.read_within(None)?;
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

fn write(stream: Arc<dyn Stream>, replies: &Receiver<Reply>) {
    let mut line_out = Line(Arc::clone(&stream));
    for reply in replies {
        let Ok(mut line) = serde_json::to_vec(&reply) else {
            continue;
        };
        line.push(b'\n');
        if line_out.write_all(&line).is_err() {
            break;
        }
    }
    stream.close();
}
