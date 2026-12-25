//! The service and the files together: a text is on trial as long as the
//! profile is, whatever becomes of the window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::link::lock;
use crate::{Ask, Files, Folders, Link, Refusal};

/// A page that does not renew its wish for plain keys for this long is gone or
/// stuck, even if the program around it is not. It renews it every 2 s.
const PLAIN: Duration = Duration::from_secs(6);

/// Plain keys for a field of the window.
#[derive(Default)]
struct Plain {
    until: Option<Instant>,
    /// A thread looks after the end.
    watched: bool,
}

pub struct Shell {
    pub link: Arc<Link>,
    pub files: Arc<Files>,
    plain: Arc<Mutex<Plain>>,
    patience: Duration,
    /// This window asked for the recording.
    records: Arc<AtomicBool>,
}

impl Shell {
    /// `heard` is told what the service says later than its answers: news, how
    /// a wish for a recording went on, the end of a trial (after the file is
    /// right), and `gone` when the connection closes.
    pub fn new(folders: &Folders, heard: impl Fn(Value) + Send + Sync + 'static) -> Self {
        let files = Arc::new(Files::new(folders.profiles.clone(), &folders.state));
        let plain = Arc::<Mutex<Plain>>::default();
        let records = Arc::<AtomicBool>::default();
        let (settle, wish, recording) =
            (Arc::clone(&files), Arc::clone(&plain), Arc::clone(&records));
        let hear = move |id: u64, body: Value| {
            match body["is"].as_str() {
                Some("trial_ended") => settle.ended(id, body["kept"] == true),
                // Another program may begin one now: it is not ours to end.
                Some("record_refused") => recording.store(false, Ordering::Release),
                // The next wish for plain keys is a new one.
                Some("gone") => lock(&wish).until = None,
                _ => {}
            }
            heard(body);
        };
        let link = Link::new(folders.socket.clone(), Arc::new(hear));
        Self {
            link: Arc::new(link),
            files,
            plain,
            patience: PLAIN,
            records,
        }
    }

    /// Passes a request of the window on.
    ///
    /// # Errors
    ///
    /// When the service refuses or is not there.
    pub fn ask(&self, request: &Ask) -> Result<Value, Refusal> {
        let answer = self.link.ask(request);
        if let (Ask::Record { on }, Ok(_)) = (request, &answer) {
            self.records.store(*on, Ordering::Release);
        }
        answer
    }

    /// Gives up on a silent page after `patience`.
    #[must_use]
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// Lets the keys through unchanged while a field of the window listens.
    /// It has to be asked for again and again. Three things end it: the page
    /// says so, the page falls silent, or the connection closes because this
    /// program ended, in whatever way.
    ///
    /// # Errors
    ///
    /// When the service refuses.
    pub fn plain_keys(&self, on: bool) -> Result<Value, Refusal> {
        let mut plain = lock(&self.plain);
        let until = Instant::now() + self.patience;
        if on && plain.until.is_some() {
            plain.until = Some(until);
            return Ok(serde_json::json!({"is": "done"}));
        }
        let answer = self.link.ask(&Ask::PlainKeys { on })?;
        plain.until = on.then_some(until);
        if on && !plain.watched {
            plain.watched = true;
            let (link, plain) = (Arc::downgrade(&self.link), Arc::clone(&self.plain));
            std::thread::spawn(move || watch(&link, &plain));
        }
        Ok(answer)
    }

    /// The window closes: nothing of it may stay behind. A recording that no
    /// window shows any more is forgotten.
    pub fn leave(&self) {
        self.files.give_up();
        if self.records.swap(false, Ordering::AcqRel) {
            let _ = self.link.ask(&Ask::Record { on: false });
        }
        if lock(&self.plain).until.is_some() {
            // Without a service there is nothing to wake.
            let _ = self.plain_keys(false);
        }
    }

    /// Writes `text` into the file of `profile` and tries it.
    ///
    /// # Errors
    ///
    /// When it cannot be written or the service refuses it. The file is as
    /// before then.
    pub fn try_text(&self, profile: String, text: &str) -> Result<Value, Refusal> {
        let id = self.link.reserve();
        let begun = self.files.begin(&profile, text, id)?;
        let answer = self.link.ask_as(id, &Ask::Use { profile });
        if answer.is_err() {
            self.files.refused(begun);
        }
        answer
    }
}

/// Ends plain keys that nobody renews.
fn watch(link: &Weak<Link>, plain: &Mutex<Plain>) {
    loop {
        let left = {
            let mut plain = lock(plain);
            let left = plain
                .until
                .map(|u| u.saturating_duration_since(Instant::now()));
            match left {
                Some(left) if !left.is_zero() => left,
                late => {
                    if let (Some(_), Some(link)) = (late, link.upgrade()) {
                        let _ = link.ask(&Ask::PlainKeys { on: false });
                    }
                    *plain = Plain::default();
                    return;
                }
            }
        };
        std::thread::sleep(left);
    }
}
