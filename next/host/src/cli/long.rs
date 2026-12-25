//! The commands that ask more than once or stay until something happened.

use std::io::{BufRead, IsTerminal, Write};
use std::process::ExitCode;

use super::{answer_of, Asking};
use crate::print;
use crate::protocol::{Answer, Ask, Body, Fault};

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
}
