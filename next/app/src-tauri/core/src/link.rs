//! One connection to the service. It stays open: the service ends a trial when
//! the program that began it is gone, and tells its news there.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::wire::Wire;
use crate::Refusal;

const VERSION: u32 = 1;
const PATIENCE: Duration = Duration::from_secs(10);

/// What the window may ask. The service knows more, like its own end; a
/// request that is not here is not passed on.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case", deny_unknown_fields)]
pub enum Ask {
    Status,
    /// The status now, and later whenever it changes.
    News,
    /// The rules that are running.
    Rules,
    /// The rules with this fingerprint, also those of earlier keys in the
    /// recording of this connection.
    RulesOf {
        fingerprint: String,
    },
    Devices,
    Profiles,
    Use {
        profile: String,
    },
    Keep,
    Back,
    Pause,
    Resume,
    PlainKeys {
        on: bool,
    },
    Record {
        on: bool,
        /// The language of the notice that keyrx itself shows.
        japanese: bool,
    },
    Why {
        all_keys: bool,
        japanese: bool,
    },
    Save {
        all_keys: bool,
        confirmed: bool,
    },
}

type Answer = Result<Value, Refusal>;

/// Called with what comes later than an answer, and the id of its request: news,
/// how a wish for a recording went on, the end of a trial. `gone`: the
/// connection is closed, and what depended on it is over.
pub type Heard = Arc<dyn Fn(u64, Value) + Send + Sync>;

#[derive(Default)]
struct Waiting {
    /// The connection is broken; a new one is needed.
    closed: bool,
    answers: BTreeMap<u64, SyncSender<Answer>>,
    trial: Option<u64>,
}

struct Open {
    wire: Wire,
    waiting: Arc<Mutex<Waiting>>,
}

impl Drop for Open {
    fn drop(&mut self) {
        // The reading thread has the connection too; this ends both.
        self.wire.close();
    }
}

pub struct Link {
    /// The first one that answers is the service.
    sockets: Vec<PathBuf>,
    heard: Heard,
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
    pub fn new(sockets: Vec<PathBuf>, heard: Heard) -> Self {
        Self {
            sockets,
            heard,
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
        now.wire
            .write_all(line.as_bytes())
            .map_err(|e| offline(&e))?;
        *open = Some(now);
        Ok(())
    }

    fn reach(&self) -> std::io::Result<Wire> {
        let mut tried = Vec::new();
        for socket in &self.sockets {
            match Wire::connect(socket, PATIENCE) {
                Ok(wire) => return Ok(wire),
                Err(e) => tried.push(format!("{}: {e}", socket.display())),
            }
        }
        Err(std::io::Error::other(tried.join(", then ")))
    }

    /// Ends the connection, and with it a trial, plain keys and a recording:
    /// the service takes them back itself. The next question makes a new one.
    pub fn close(&self) {
        drop(lock(&self.open).take());
    }

    fn connect(&self) -> std::io::Result<Open> {
        let wire = self.reach()?;
        let waiting = Arc::new(Mutex::new(Waiting::default()));
        let (reader, shared, heard) = (wire.clone(), Arc::clone(&waiting), Arc::clone(&self.heard));
        std::thread::spawn(move || read(reader, &shared, &heard));
        Ok(Open { wire, waiting })
    }
}

fn read(wire: Wire, waiting: &Mutex<Waiting>, heard: &Heard) {
    for line in BufReader::new(wire).lines() {
        let Ok(line) = line else { break };
        let Ok(reply) = serde_json::from_str::<Value>(&line) else {
            break;
        };
        take(reply, waiting, heard);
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
        heard(id, end);
    }
    heard(0, json!({"is": "gone"}));
}

fn take(mut reply: Value, waiting: &Mutex<Waiting>, heard: &Heard) {
    let id = reply["id"].as_u64().unwrap_or(0);
    let body = reply["ok"].take();
    let mut now = lock(waiting);
    if body["is"] == "trial" {
        now.trial = Some(id);
    }
    if body["is"] == "trial_ended" && now.trial == Some(id) {
        now.trial = None;
    }
    let tell = now.answers.remove(&id);
    // `heard` may ask something, which needs the lock.
    drop(now);
    let Some(tell) = tell else {
        if !body.is_null() {
            heard(id, body);
        }
        return;
    };
    let answer = if body.is_null() {
        let refusal = serde_json::from_value(reply["error"].take());
        Err(refusal.unwrap_or_else(|e| offline(&e)))
    } else {
        Ok(body)
    };
    // Whoever asked may have stopped waiting.
    let _ = tell.send(answer);
}
