//! `keyrx apps`: tells the service which program is in front.

use std::io::Write;
use std::process::ExitCode;

use super::Asking;
use crate::client::Client;
use crate::in_front::{watch, May, Seen, Where};
use crate::orders::InFront;
use crate::protocol::{Ask, Body, Fault, FaultKind, Reason};
use crate::say::say;

impl<O> Asking<'_, O> {
    /// Stays until the desktop is gone.
    pub(super) fn apps(&self, show: bool, may: May) -> Result<ExitCode, Fault> {
        let failed = |why: String| Fault::new(FaultKind::Files, why);
        let open = match self.system.in_front {
            Where::Apart(open) => open,
            // To find the name for a rule.
            Where::Inside(open) if show => open,
            Where::Inside(_) => return Err(failed("the service looks by itself here".into())),
            Where::Nowhere(why) => return Err(failed(why.into())),
        };
        let (mut before, mut line) = (None, Line::default());
        let mut say = |seen: Seen| {
            if !show {
                line.tell(self, seen);
                return true;
            }
            before.as_ref() == Some(&seen) || {
                let goes_on = print(&seen);
                before = Some(seen);
                goes_on
            }
        };
        let gone = loop {
            match open(may) {
                Ok(mut eye) => break watch(&mut *eye, say),
                // It may only be starting.
                Err(why @ Reason::DesktopSilent) => {
                    if !say(Seen::Unknown(why)) {
                        break Ok(());
                    }
                }
                Err(why) => return Err(failed(why.to_string())),
            }
        };
        gone.map_err(|e| failed(format!("the desktop is gone: {e}")))?;
        Ok(ExitCode::SUCCESS)
    }
}

/// `false` if nobody reads it any more.
fn print(seen: &Seen) -> bool {
    let line = match seen {
        Seen::Program(name) => format!("{name:?}"),
        Seen::Nothing => "(no window)".into(),
        Seen::Unknown(why) => format!("(not known: {why})"),
    };
    let mut out = std::io::stdout();
    writeln!(out, "{line}").and_then(|()| out.flush()).is_ok()
}

/// The connection to the service, which can come later than this program, and
/// start again.
#[derive(Default)]
struct Line {
    client: Option<Client>,
    /// Said once, not every three seconds. Never a name of a program.
    complained: Option<String>,
}

impl Line {
    fn tell<O>(&mut self, asking: &Asking<'_, O>, seen: Seen) {
        let trouble = self.try_to_tell(asking, seen).err();
        if let Some(why) = trouble.as_ref().filter(|_| trouble != self.complained) {
            say(why);
        }
        self.complained = trouble;
    }

    fn try_to_tell<O>(&mut self, asking: &Asking<'_, O>, seen: Seen) -> Result<(), String> {
        let InFront { names, because } = seen.into();
        let ask = Ask::SetApp {
            names,
            because: because.as_ref().map(ToString::to_string),
            reason: because,
        };
        // A service that has started again since then has closed the old one.
        let old = self.client.take();
        let old = old.and_then(|mut client| Some((client.ask(ask.clone()).ok()?, client)));
        let (reply, client) = if let Some(both) = old {
            both
        } else {
            let mut client = asking.connect().map_err(|fault| fault.message)?;
            let reply = client.ask(ask);
            let reply = reply.map_err(|e| format!("the service does not answer: {e}"))?;
            (reply, client)
        };
        // Also if it was refused: the other source may end.
        self.client = Some(client);
        match reply.body {
            Body::Ok(_) => Ok(()),
            Body::Error(fault) => Err(fault.message),
        }
    }
}
