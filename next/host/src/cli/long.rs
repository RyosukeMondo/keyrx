//! The commands that ask more than once or stay until something happened.

use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use super::{answer_of, Asking};
use crate::print;
use crate::protocol::{Answer, Ask, Body, Fault, FaultKind};

impl<O> Asking<'_, O> {
    /// Stays until the trial is over: the service goes back when this
    /// connection closes.
    pub(super) fn try_out(&self, profile: &str) -> Result<ExitCode, Fault> {
        let mut client = self.connect()?;
        let profile = profile.to_owned();
        let begun = answer_of(client.ask(Ask::Use { profile }))?;
        print::body(&Body::Ok(begun), self.json);
        if !self.json && std::io::stdin().is_terminal() {
            print!("Keep it? [y/N] ");
            let _ = std::io::stdout().flush();
            let mut other = self.connect()?;
            std::thread::spawn(move || {
                let mut line = String::new();
                let read = std::io::stdin().lock().read_line(&mut line);
                let yes = matches!(line.trim(), "y" | "Y" | "yes");
                // The outcome is read by the thread that waits for it.
                if read.is_ok() {
                    let _ = other.ask(if yes { Ask::Keep } else { Ask::Back });
                }
            });
        }
        let ended = answer_of(client.hear(None))?;
        let kept = matches!(ended, Answer::TrialEnded { kept: true, .. });
        print::body(&Body::Ok(ended), self.json);
        Ok(ExitCode::from(u8::from(!kept)))
    }

    /// Prints the status after every change until the service ends.
    pub(super) fn follow(&self) -> Result<ExitCode, Fault> {
        let mut client = self.connect()?;
        let mut news = answer_of(client.ask(Ask::News))?;
        loop {
            self.show(news);
            news = answer_of(client.hear(None))?;
        }
    }

    /// Stays until somebody confirmed it on the keyboard, or nobody did.
    pub(super) fn record(&self) -> Result<ExitCode, Fault> {
        let mut client = self.connect()?;
        let mut answer = answer_of(client.ask(Ask::Record { on: true }))?;
        if matches!(answer, Answer::ConfirmOnKeyboard { .. }) {
            self.show(answer);
            answer = answer_of(client.hear(None))?;
        }
        let began = matches!(answer, Answer::RecordBegan);
        self.show(answer);
        Ok(ExitCode::from(u8::from(!began)))
    }

    pub(super) fn save(
        &self,
        file: &Path,
        all_keys: bool,
        confirmed: bool,
    ) -> Result<ExitCode, Fault> {
        let failed = |e: std::io::Error| {
            let message = format!("{}: {e}", file.display());
            Fault::new(FaultKind::Files, message)
        };
        let answer = self.ask(Ask::Save {
            all_keys,
            confirmed,
        })?;
        let Answer::Saved { recording, .. } = &answer else {
            print::body(&Body::Ok(answer), self.json);
            return Ok(ExitCode::FAILURE);
        };
        // Never over an old file. The umask makes it private.
        let mut out = std::fs::File::create_new(file).map_err(failed)?;
        out.write_all(recording.as_bytes()).map_err(failed)?;
        if self.json {
            return Ok(self.show(Answer::Done));
        }
        println!("Written to {}", file.display());
        Ok(ExitCode::SUCCESS)
    }
}
