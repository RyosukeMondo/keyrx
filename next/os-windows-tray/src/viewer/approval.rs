//! A native question must never hold up the local HTTP loop. Polling the
//! same attempt can collect its answer once, only for the original action.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::{fault, lock, Consent, Result};

const WAIT: Duration = Duration::from_secs(60);
pub(super) const AGAIN: Duration = Duration::from_secs(20);
type AskUser = Arc<dyn Fn(Consent, Cancellation) -> bool + Send + Sync>;

#[derive(Clone)]
pub struct Cancellation {
    cancelled: Arc<AtomicBool>,
    started: Instant,
}

impl Cancellation {
    #[must_use]
    pub fn expired(&self) -> bool {
        self.cancelled.load(Ordering::Acquire) || self.started.elapsed() >= WAIT
    }
}

struct Question {
    action: Consent,
    attempt: u64,
    revision: u64,
    signal: Cancellation,
    reply: mpsc::Receiver<(bool, Instant)>,
}

impl Drop for Question {
    fn drop(&mut self) {
        self.signal.cancelled.store(true, Ordering::Release);
    }
}

#[derive(Default)]
struct Requests {
    newest: u64,
    question: Option<Question>,
}

pub(super) struct Approval {
    ask: Option<AskUser>,
    requests: Mutex<Requests>,
}

impl Approval {
    pub fn new(ask: Option<AskUser>) -> Self {
        Self {
            ask,
            requests: Mutex::default(),
        }
    }

    pub fn raised(&self) -> bool {
        self.ask.is_some()
    }

    pub fn end(&self, attempt: u64) {
        let mut state = lock(&self.requests);
        state.newest = state.newest.max(attempt);
        if state
            .question
            .as_ref()
            .is_some_and(|q| q.attempt == attempt)
        {
            state.question = None;
        }
    }

    // None means that the user has not answered yet. The time is that of
    // the answer, not when the page next happened to ask about it.
    pub fn request(&self, action: Consent, attempt: u64, revision: u64) -> Result<Option<Instant>> {
        let mut state = lock(&self.requests);
        if attempt > state.newest {
            state.newest = attempt;
            state.question = None;
            let Some(ask) = self.ask.clone() else {
                return Ok(Some(Instant::now()));
            };
            let (send, reply) = mpsc::channel();
            let signal = Cancellation {
                cancelled: Arc::default(),
                started: Instant::now(),
            };
            let stop = signal.clone();
            std::thread::Builder::new()
                .spawn(move || {
                    let yes = ask(action, stop);
                    let _ = send.send((yes, Instant::now()));
                })
                .map_err(|_| fault("確認ウィンドウを開けませんでした。"))?;
            state.question = Some(Question {
                action,
                attempt,
                revision,
                signal,
                reply,
            });
            return Ok(None);
        }
        let Some(q) = state
            .question
            .as_ref()
            .filter(|q| q.attempt == attempt && q.action == action && q.revision == revision)
        else {
            return Err(fault("確認を取り消しました。"));
        };
        let result = match q.reply.try_recv() {
            Ok((true, time))
                if time.duration_since(q.signal.started) < WAIT && time.elapsed() < AGAIN =>
            {
                Ok(Some(time))
            }
            Err(mpsc::TryRecvError::Empty) if !q.signal.expired() => return Ok(None),
            Ok((false, _)) if !q.signal.expired() => Err(fault(match action {
                Consent::Try => "許可しなかったため、確認を始めませんでした。",
                Consent::Save => "保存を取り消しました。",
                Consent::Reload => "読み込み直しを取り消しました。",
            })),
            _ => Err(fault("確認の時間が切れました。もう一度お試しください。")),
        };
        state.question = None;
        result
    }
}
