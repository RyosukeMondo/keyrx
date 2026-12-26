//! `keyrx record`: a recording belongs to the connection that asked for it, so
//! this program stays and answers questions about it.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};

use clap::{CommandFactory, Parser};

use super::{answer_of, print, Asking};
use crate::client::Client;
use crate::protocol::{Answer, Ask, Body, Fault, FaultKind, SavedBefore};

/// What can be typed while it records. An empty line is `why`.
#[derive(Parser)]
#[command(no_binary_name = true, disable_help_flag = true)]
enum Line {
    /// Say for the latest keys what they did and why. Other keys than those
    /// that decide something are hidden.
    Why {
        /// Name every key.
        #[arg(long)]
        all_keys: bool,
        /// Explain in Japanese.
        #[arg(long)]
        ja: bool,
    },
    /// Write the recording to a new file, and to further ones what was typed
    /// before the rules changed.
    Save {
        file: PathBuf,
        /// Write down every key, not only those that decide something.
        #[arg(long)]
        all_keys: bool,
        /// It is all right that some keys that can type are readable.
        #[arg(long)]
        yes: bool,
    },
    /// Go on for another ten minutes. It has to be confirmed again.
    More,
    /// Stop and forget.
    Stop,
}

/// Where the answers to `save` go, by the id of the question.
type Files = Arc<Mutex<BTreeMap<u64, PathBuf>>>;

impl<O> Asking<'_, O> {
    /// Stays until the recording ends.
    pub(super) fn record(&self, japanese: bool) -> Result<ExitCode, Fault> {
        let on = true;
        let mut client = self.connect()?;
        let mut answer = answer_of(client.ask(Ask::Record { on, japanese }))?;
        if matches!(answer, Answer::ConfirmOnKeyboard { .. }) {
            self.show(answer);
            answer = answer_of(client.hear(None))?;
        }
        let began = matches!(answer, Answer::RecordBegan { .. });
        self.show(answer);
        if !began {
            return Ok(ExitCode::FAILURE);
        }
        if !self.json {
            println!("{}", Line::command().render_help());
        }
        let files = Files::default();
        let twin = client.twin();
        let theirs = Arc::clone(&files);
        std::thread::spawn(move || ask_lines(twin, &theirs, japanese));
        loop {
            let reply = client.hear(None).map_err(|e| broken(&e))?;
            let file = lock(&files).remove(&reply.id);
            match (reply.body, file) {
                (
                    Body::Ok(Answer::Saved {
                        before, recording, ..
                    }),
                    Some(file),
                ) => match write_all(&file, &before, &recording) {
                    Ok(_) if self.json => drop(self.show(Answer::Done)),
                    Ok(files) => files
                        .iter()
                        .for_each(|f| println!("Written to {}", f.display())),
                    Err(fault) => print::body(&Body::Error(fault), self.json),
                },
                (Body::Ok(ended @ Answer::RecordEnded { .. }), _) => return Ok(self.show(ended)),
                // Said by `record_ended` already.
                (Body::Ok(Answer::Done), _) => {}
                (body, _) => print::body(&body, self.json),
            }
        }
    }
}

fn broken(e: &std::io::Error) -> Fault {
    let message = format!("the service does not answer: {e}");
    Fault::new(FaultKind::NoService, message)
}

fn lock(files: &Files) -> std::sync::MutexGuard<'_, BTreeMap<u64, PathBuf>> {
    files.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks what is typed on standard input. Its end ends the recording.
fn ask_lines(mut client: Client, files: &Files, japanese: bool) {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let words = if line.trim().is_empty() { "why" } else { &line };
        let ask = match Line::try_parse_from(words.split_whitespace()) {
            Err(e) => {
                eprintln!("{e}");
                continue;
            }
            Ok(Line::Stop) => break,
            Ok(Line::More) => Ask::Record { on: true, japanese },
            Ok(Line::Why { all_keys, ja }) => Ask::Why {
                all_keys,
                japanese: ja || japanese,
            },
            Ok(Line::Save {
                file,
                all_keys,
                yes,
            }) => {
                // Before the answer can come.
                lock(files).insert(client.next_id(), file);
                Ask::Save {
                    all_keys,
                    confirmed: yes,
                }
            }
        };
        if client.say(ask).is_err() {
            return;
        }
    }
    let _ = client.say(Ask::Record {
        on: false,
        japanese,
    });
}

/// The latest keys go to `file`. What was typed under other rules before goes to
/// files of its own, `NAME.before-1` and so on, 1 for the oldest.
fn write_all(file: &Path, before: &[SavedBefore], latest: &str) -> Result<Vec<PathBuf>, Fault> {
    let numbered = |number: usize| {
        let mut name = file.as_os_str().to_owned();
        name.push(format!(".before-{number}"));
        PathBuf::from(name)
    };
    let parts = (1..)
        .map(numbered)
        .zip(before.iter().map(|p| &*p.recording));
    let mut written = Vec::new();
    for (file, text) in std::iter::once((file.to_owned(), latest)).chain(parts) {
        write(&file, text)?;
        written.push(file);
    }
    Ok(written)
}

/// Never over an old file. The umask makes it private.
fn write(file: &Path, recording: &str) -> Result<(), Fault> {
    let written = std::fs::File::create_new(file);
    let written = written.and_then(|mut out| out.write_all(recording.as_bytes()));
    written.map_err(|e| {
        let message = format!("{}: {e}", file.display());
        Fault::new(FaultKind::Files, message)
    })
}
