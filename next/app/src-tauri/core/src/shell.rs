//! The service and the files together: a text is on trial as long as the
//! profile is, whatever becomes of the window.

use std::sync::Arc;

use serde_json::Value;

use crate::{Ask, Files, Folders, Link, Refusal};

pub struct Shell {
    pub link: Link,
    pub files: Arc<Files>,
}

impl Shell {
    /// `ended` is told the end of each trial, after the file is right.
    pub fn new(folders: &Folders, ended: impl Fn(Value) + Send + Sync + 'static) -> Self {
        let files = Arc::new(Files::new(folders.profiles.clone(), &folders.state));
        let settle = Arc::clone(&files);
        let ended = move |id: u64, end: Value| {
            settle.ended(id, end["kept"] == true);
            ended(end);
        };
        let link = Link::new(folders.socket.clone(), Arc::new(ended));
        Self { link, files }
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
