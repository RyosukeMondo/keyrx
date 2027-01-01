//! A focused trial or native layout window holds one pipe open to
//! let them through. A frozen or lost page cannot keep that pipe open.
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use keyrx_host::client::Client;
use keyrx_host::protocol::{Answer, Ask};
use serde_json::{json, Value};

use super::{ask, fault, Consent, Result, Viewer};

const SILENCE: Duration = Duration::from_millis(1500);
const LIMIT: Duration = Duration::from_secs(60);

struct Active {
    // Closing this client, even on error, restores the keys.
    client: Client,
    request: Ask,
    attempt: u64,
    started: Instant,
    latest: Instant,
}

impl Active {
    fn valid(&self) -> bool {
        self.started.elapsed() < LIMIT && self.latest.elapsed() < SILENCE
    }
}

#[derive(Default)]
pub(super) struct Lease {
    active: Arc<Mutex<Option<Active>>>,
    pending: Mutex<Option<(u64, Instant, u64)>>,
    newest: Mutex<u64>,
}

pub(super) fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Lease {
    pub(super) fn busy(&self) -> bool {
        lock(&self.active).is_some()
            || lock(&self.pending)
                .as_ref()
                .is_some_and(|(_, t, _)| Instant::now() < *t)
    }

    pub(super) fn end(&self, attempt: u64) {
        let mut newest = lock(&self.newest);
        *newest = (*newest).max(attempt);
        let mut pending = lock(&self.pending);
        if pending.is_some_and(|(id, _, _)| id == attempt) {
            *pending = None;
        }
        let mut active = lock(&self.active);
        if active.as_ref().is_some_and(|v| v.attempt == attempt) {
            *active = None;
        }
    }

    pub(super) fn renew(&self, attempt: u64) -> Result<Value> {
        // The expiry thread must always be able to close the pipe, even
        // when the old service is hung. Never block it on an IPC request.
        let (mut client, request) = {
            let active = lock(&self.active);
            let lease = active
                .as_ref()
                .filter(|v| v.attempt == attempt && v.valid())
                .ok_or_else(|| fault("確認を終了しました。"))?;
            (lease.client.twin(), lease.request.clone())
        };
        let safe = matches!(ask(&mut client, request), Ok(Answer::Done));
        let mut active = lock(&self.active);
        let same = active.as_mut().filter(|v| v.attempt == attempt);
        let lease = same.ok_or_else(|| fault("確認を終了しました。"))?;
        if !safe || !lease.valid() {
            *active = None;
            return Err(fault("確認を終了しました。"));
        }
        lease.latest = Instant::now();
        Ok(json!({ "ok": true }))
    }

    fn begin(&self, client: Client, request: Ask, started: Instant, attempt: u64) -> Result<Value> {
        let mut pipe = lock(&self.active);
        let next = Active {
            client,
            request,
            attempt,
            started,
            latest: started,
        };
        if !next.valid() {
            return Err(fault("応答が遅いため確認を中止しました。"));
        }
        *pipe = Some(next);
        let shared = Arc::downgrade(&self.active);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(100));
            let Some(shared) = shared.upgrade() else {
                break;
            };
            let mut pipe = lock(&shared);
            let Some(active) = &*pipe else { break };
            if active.started != started {
                break;
            }
            if !active.valid() {
                *pipe = None;
                break;
            }
        });
        Ok(json!({ "ok": true }))
    }
}

impl Viewer {
    pub(super) fn prepare(&self, attempt: u64, revision: u64) -> Result<Value> {
        let mut newest = lock(&self.lease.newest);
        if attempt < *newest || attempt == 0 {
            return Err(fault("確認を取り消しました。"));
        }
        if self.consent.raised() {
            lock(&self.shown).at(revision)?;
        }
        *newest = attempt;
        let Some(granted) = self.consent.request(Consent::Try, attempt, revision)? else {
            return Ok(json!({"waiting": true}));
        };
        let again = self.consent.raised();
        let until = granted
            + if again {
                super::approval::AGAIN
            } else {
                SILENCE
            };
        *lock(&self.lease.pending) = Some((attempt, until, revision));
        Ok(
            json!({ "ok": true, "again": again, "remaining": until.saturating_duration_since(Instant::now()).as_millis() }),
        )
    }

    pub(super) fn try_keys(&self, attempt: u64) -> Result<Value> {
        let started = Instant::now();
        let revision = {
            let mut pending = lock(&self.lease.pending);
            let Some((_, until, revision)) = pending.filter(|(id, _, _)| *id == attempt) else {
                return Err(fault("確認を取り消しました。"));
            };
            *pending = None;
            if started >= until {
                return Err(fault("許可の時間が切れました。もう一度お試しください。"));
            }
            revision
        };
        let request = {
            let shown = lock(&self.shown);
            let target = shown.at(revision)?;
            let (Some(name), Some(loaded_ms)) = (&target.expected, target.loaded_ms) else {
                return Err(fault("動作中の設定がありません。"));
            };
            Ask::TryKeys {
                expected: name.clone(),
                loaded_ms,
            }
        };
        let mut client = (self.connect)().map_err(fault)?;
        if started.elapsed() >= SILENCE || *lock(&self.lease.newest) != attempt {
            return Err(fault("確認を取り消しました。"));
        }
        if !matches!(ask(&mut client, request.clone())?, Answer::Done) {
            return Err(fault("確認を開始できませんでした。"));
        }
        self.lease.begin(client, request, started, attempt)
    }
}

impl Lease {
    pub(super) fn alive(&self, id: u64) -> impl Fn() -> bool + Send + 'static + use<> {
        let weak = Arc::downgrade(&self.active);
        move || {
            weak.upgrade().is_some_and(|pipe| {
                lock(&pipe)
                    .as_ref()
                    .is_some_and(|v| v.attempt == id && v.valid())
            })
        }
    }
}
