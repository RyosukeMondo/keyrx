//! One connection to the service. It stays open: the service ends a trial when
//! the program that began it is gone.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::Refusal;

const VERSION: u32 = 1;
const PATIENCE: Duration = Duration::from_secs(10);

/// What the window may ask. The service knows more, like its own end; a
/// request that is not here is not passed on.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case", deny_unknown_fields)]
pub enum Ask {
    Status,
    Devices,
    Profiles,
    Use { profile: String },
    Keep,
    Back,
    Pause,
    Resume,
    PlainKeys { on: bool },
    Record { on: bool },
    Why { all_keys: bool, japanese: bool },
    Save { all_keys: bool, confirmed: bool },
}

type Answer = Result<Value, Refusal>;

/// Called with the id of the request that began a trial, and its end.
pub type Ended = Arc<dyn Fn(u64, Value) + Send + Sync>;

#[derive(Default)]
struct Waiting {
    /// The connection is broken; a new one is needed.
    closed: bool,
    answers: BTreeMap<u64, SyncSender<Answer>>,
    trial: Option<u64>,
}

struct Open {
    stream: UnixStream,
    waiting: Arc<Mutex<Waiting>>,
}

impl Drop for Open {
    fn drop(&mut self) {
        // The reading thread has the connection too; this ends both.
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

pub struct Link {
    socket: PathBuf,
    ended: Ended,
    open: Mutex<Option<Open>>,
    next: AtomicU64,
}

/// A thread that died with the lock leaves data that is still whole here.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn offline(e: &dyn std::fmt::Display) -> Refusal {
    Refusal::new("no_service", format!("the service does not answer: {e}"))
}

impl Link {
    #[must_use]
    pub fn new(socket: PathBuf, ended: Ended) -> Self {
        Self {
            socket,
            ended,
            open: Mutex::default(),
            next: AtomicU64::new(1),
        }
    }

    /// The id for a request that is sent later with [`Link::ask_as`].
    pub fn reserve(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    /// # Errors
    ///
    /// What the service refuses, or `no_service`.
    pub fn ask(&self, ask: &Ask) -> Answer {
        self.ask_as(self.reserve(), ask)
    }

    /// # Errors
    ///
    /// What the service refuses, or `no_service`.
    pub fn ask_as(&self, id: u64, ask: &Ask) -> Answer {
        let mut request = serde_json::to_value(ask).map_err(|e| offline(&e))?;
        request["v"] = json!(VERSION);
        request["id"] = json!(id);
        let (tell, answer) = sync_channel(1);
        self.send(id, &format!("{request}\n"), tell)?;
        answer
            .recv_timeout(PATIENCE)
            .unwrap_or_else(|e| Err(offline(&e)))
    }

    fn send(&self, id: u64, line: &str, tell: SyncSender<Answer>) -> Result<(), Refusal> {
        let mut open = lock(&self.open);
        let usable = open.take().filter(|o| !lock(&o.waiting).closed);
        let mut now = match usable {
            Some(now) => now,
            None => self.connect().map_err(|e| offline(&e))?,
        };
        lock(&now.waiting).answers.insert(id, tell);
        now.stream
            .write_all(line.as_bytes())
            .map_err(|e| offline(&e))?;
        *open = Some(now);
        Ok(())
    }

    fn connect(&self) -> std::io::Result<Open> {
        let stream = UnixStream::connect(&self.socket)?;
        stream.set_write_timeout(Some(PATIENCE))?;
        let waiting = Arc::new(Mutex::new(Waiting::default()));
        let (reader, shared, ended) = (
            stream.try_clone()?,
            Arc::clone(&waiting),
            Arc::clone(&self.ended),
        );
        std::thread::spawn(move || read(reader, &shared, &ended));
        Ok(Open { stream, waiting })
    }
}

fn read(stream: UnixStream, waiting: &Mutex<Waiting>, ended: &Ended) {
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        let Ok(reply) = serde_json::from_str::<Value>(&line) else {
            break;
        };
        heard(reply, waiting, ended);
    }
    let trial = {
        let mut waiting = lock(waiting);
        waiting.closed = true;
        // Whoever still waits learns it at once.
        waiting.answers.clear();
        waiting.trial.take()
    };
    if let Some(id) = trial {
        let end =
            json!({"is": "trial_ended", "profile": "", "kept": false, "because": "no_service"});
        ended(id, end);
    }
}

fn heard(mut reply: Value, waiting: &Mutex<Waiting>, ended: &Ended) {
    let id = reply["id"].as_u64().unwrap_or(0);
    let body = reply["ok"].take();
    if body["is"] == "trial_ended" {
        {
            let mut waiting = lock(waiting);
            if waiting.trial == Some(id) {
                waiting.trial = None;
            }
        }
        ended(id, body);
        return;
    }
    let mut waiting = lock(waiting);
    let Some(tell) = waiting.answers.remove(&id) else {
        return;
    };
    let answer = if body.is_null() {
        let refusal = serde_json::from_value(reply["error"].take());
        Err(refusal.unwrap_or_else(|e| offline(&e)))
    } else {
        if body["is"] == "trial" {
            waiting.trial = Some(id);
        }
        Ok(body)
    };
    // Whoever asked may have stopped waiting.
    let _ = tell.send(answer);
}
