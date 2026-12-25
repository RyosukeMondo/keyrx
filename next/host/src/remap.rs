//! Keyboards, engine and output: from a pressed key to a sent one.

mod give_back;

use std::sync::Arc;

use keyrx_engine::{matches_pattern, Emit, Engine, Keymap, Micros, Silent};
use keyrx_journal::{Event as Kept, InputMethod, What};

use crate::board::{Board, Hold};
use crate::choice::Choice;
use crate::memory::Memory;
use crate::orders::{Changed, Profile, Recorded};
use crate::os::{KeyboardId, Os, OsError, Signal, State, Taken};
use crate::protocol::{Device, Reason};
use crate::sent::Sent;

/// How long after a failure a keyboard is tried again.
const RETRY: Micros = 2_000_000;

pub struct Remap<O> {
    pub os: O,
    engine: Engine,
    memory: Memory,
    sent: Sent,
    boards: Vec<Board>,
    input_method: InputMethod,
    /// The names of the application in front, if it is known.
    app: Option<Vec<String>>,
    retry_at: Option<Micros>,
}

impl<O: Os> Remap<O> {
    pub fn new(os: O) -> Self {
        Self {
            os,
            engine: Engine::new(Arc::default()),
            memory: Memory::default(),
            sent: Sent::default(),
            boards: Vec::new(),
            input_method: InputMethod::default(),
            app: None,
            retry_at: None,
        }
    }

    /// From now on the rules of `profile` apply. Everything held is released
    /// first. A recording goes on and knows which key had which rules.
    pub fn set_rules(&mut self, profile: Option<Profile>, how: Changed) -> Result<(), OsError> {
        self.release_all()?;
        let keymap = profile.as_ref().map(|p| Arc::clone(&p.loaded.keymap));
        self.engine = Engine::new(keymap.unwrap_or_default());
        let now = self.os.now();
        let InputMethod { on, language } = &self.input_method;
        self.engine
            .set_ime(now, *on, language, &mut Vec::new(), &mut Silent);
        self.engine
            .set_app(now, self.app.as_deref(), &mut Vec::new(), &mut Silent);
        for board in &mut self.boards {
            if let Hold::Held(device) = &mut board.hold {
                *device = self.engine.attach(board.keyboard.names.clone());
                board.stale.clone_from(&board.down);
            }
        }
        self.memory.rules_changed(&self.engine, profile, how);
        Ok(())
    }

    /// Takes the keyboards that `choice` allows and a rule is for, and lets go
    /// of the others; of all, if it is not `on`.
    pub fn sync(&mut self, choice: &Choice, on: bool) -> Result<(), OsError> {
        let listed = self.os.keyboards()?;
        let is_listed = |id| listed.iter().any(|k| k.id == id);
        let gone = self.boards.iter().map(|b| b.keyboard.id);
        let gone: Vec<_> = gone.filter(|&id| !is_listed(id)).collect();
        for id in gone {
            self.unplugged(self.os.now(), id)?;
        }
        for keyboard in listed {
            if !self.boards.iter().any(|b| b.keyboard.id == keyboard.id) {
                self.boards.push(Board::new(keyboard));
            }
        }
        self.retry_at = None;
        self.claim(choice);
        for at in 0..self.boards.len() {
            let Some(board) = self.boards.get(at) else {
                continue;
            };
            let id = board.keyboard.id;
            let wanted = on
                && board.mine == Some(true)
                && has_rules(self.engine.keymap(), &board.keyboard.names);
            match (&board.hold, wanted) {
                (Hold::Held(_), true) | (Hold::Untouched, false) => {}
                (_, true) => self.take(id),
                (Hold::Failed(_), false) if board.mine != Some(true) => {}
                (_, false) => self.let_go(id)?,
            }
        }
        Ok(())
    }

    /// Asks for every chosen keyboard once, whether it is used now or not: a
    /// second keyrx must not take it while this one lets it rest.
    fn claim(&mut self, choice: &Choice) {
        for board in &mut self.boards {
            if board.mine.is_some() || !choice.takes(&board.keyboard.name) {
                continue;
            }
            match self.os.claim(board.keyboard.id) {
                Ok(true) => board.mine = Some(true),
                Ok(false) => {
                    board.mine = Some(false);
                    board.hold = Hold::Failed(Reason::AnotherKeyrx);
                }
                Err(why) => {
                    board.hold = Hold::Failed(why);
                    self.retry_at = Some(self.os.now().saturating_add(RETRY));
                }
            }
        }
    }

    /// The user wants it tried again: another keyrx may be gone.
    pub fn claim_again(&mut self) {
        for board in &mut self.boards {
            if board.mine == Some(false) {
                board.mine = None;
            }
        }
    }

    fn board(&mut self, id: KeyboardId) -> Option<&mut Board> {
        self.boards.iter_mut().find(|b| b.keyboard.id == id)
    }

    fn take(&mut self, id: KeyboardId) {
        let taken = self.os.take(id);
        let now = self.os.now();
        let Some(board) = self.boards.iter_mut().find(|b| b.keyboard.id == id) else {
            return;
        };
        board.hold = match taken {
            Ok(Taken::Yes) => {
                let names = board.keyboard.names.clone();
                self.memory.attach(names.clone());
                board.down.clear();
                board.stale.clear();
                Hold::Held(self.engine.attach(names))
            }
            Ok(Taken::KeysDown) => Hold::Waiting,
            Err(why) => {
                self.retry_at = Some(now.saturating_add(RETRY));
                Hold::Failed(why)
            }
        };
    }

    /// A keyboard said something. Ignored if it is not held (any more).
    pub fn input(&mut self, at: Micros, id: KeyboardId, signal: Signal) -> Result<(), OsError> {
        let Some(board) = self.boards.iter_mut().find(|b| b.keyboard.id == id) else {
            return Ok(());
        };
        let Hold::Held(device) = board.hold else {
            return Ok(());
        };
        let (key, press) = match signal {
            Signal::Key { key, press } => (key, press),
            Signal::Unnamed { code, state } => {
                board.unnamed_down.retain(|c| *c != code);
                if state != State::Up {
                    board.unnamed_down.push(code);
                }
                return self.send(&[signal]);
            }
            Signal::Motion { .. } => return self.send(&[signal]),
        };
        board.down.retain(|k| *k != key);
        if press {
            board.down.push(key);
        }
        let was_stale = board.stale.contains(&key);
        board.stale.retain(|k| *k != key);
        if was_stale && !press {
            return Ok(());
        }
        let mut out = Vec::new();
        self.engine
            .key(at, device, key, press, &mut out, &mut Silent);
        let keyboard = device.0;
        self.memory.see(Kept {
            at,
            what: What::Key {
                keyboard,
                key,
                press,
            },
        });
        self.emit(&out)
    }

    /// Everything up to `now` was handled: decides what is due.
    pub fn advance(&mut self, now: Micros) -> Result<(), OsError> {
        let mut out = Vec::new();
        self.engine.advance(now, &mut out, &mut Silent);
        self.memory.passes(now);
        self.emit(&out)
    }

    fn emit(&mut self, out: &[Emit]) -> Result<(), OsError> {
        let signals: Vec<Signal> = out.iter().copied().map(signal_of).collect();
        self.send(&signals)
    }

    fn send(&mut self, signals: &[Signal]) -> Result<(), OsError> {
        if signals.is_empty() {
            return Ok(());
        }
        signals.iter().for_each(|&s| self.sent.note(s));
        self.os.send(signals)
    }

    /// When something is due although nobody types.
    pub fn deadline(&self) -> Option<Micros> {
        [self.engine.next_deadline(), self.retry_at]
            .into_iter()
            .flatten()
            .min()
    }

    /// Whether a keyboard that failed should be tried again now.
    pub fn retry_is_due(&self, now: Micros) -> bool {
        self.retry_at.is_some_and(|at| at <= now)
    }

    /// Starts to record. `profile` has the rules that are in use.
    pub fn record(&mut self, profile: Option<Profile>) {
        self.memory.start(&self.engine, profile);
    }

    /// Stops and forgets.
    pub fn forget(&mut self) {
        self.memory.stop();
    }

    pub fn is_recording(&self) -> bool {
        self.memory.is_on()
    }

    pub fn recorded(&self) -> Option<Recorded> {
        self.memory.take()
    }

    pub fn is_held(&self, id: KeyboardId) -> bool {
        let mut boards = self.boards.iter();
        boards.any(|b| b.keyboard.id == id && matches!(b.hold, Hold::Held(_)))
    }

    pub fn held(&self) -> usize {
        let held = |b: &&Board| matches!(b.hold, Hold::Held(_));
        self.boards.iter().filter(held).count()
    }

    pub fn layers_on(&self) -> Vec<String> {
        let names = &self.engine.keymap().layers;
        let on = self.engine.layers_on();
        on.filter_map(|id| names.get(usize::from(id.0)).cloned())
            .collect()
    }

    pub fn devices(&self, choice: &Choice) -> Vec<Device> {
        self.boards.iter().map(|b| b.device(choice)).collect()
    }

    /// Another application is in front; `None`: it is not known any more.
    pub fn set_app(&mut self, at: Micros, names: Option<Vec<String>>) -> Result<(), OsError> {
        let mut out = Vec::new();
        self.engine
            .set_app(at, names.as_deref(), &mut out, &mut Silent);
        self.app.clone_from(&names);
        let what = What::App(names);
        self.memory.see(Kept { at, what });
        self.emit(&out)
    }

    /// Whether a key is down on any keyboard that is held.
    pub fn any_down(&self) -> bool {
        self.boards.iter().any(Board::any_down)
    }

    /// The input method was switched.
    pub fn set_input_method(&mut self, new: InputMethod) -> Result<(), OsError> {
        let (at, mut out) = (self.os.now(), Vec::new());
        self.engine
            .set_ime(at, new.on, &new.language, &mut out, &mut Silent);
        self.input_method.clone_from(&new);
        let what = What::InputMethod(new);
        self.memory.see(Kept { at, what });
        self.emit(&out)
    }
}

fn signal_of(emit: Emit) -> Signal {
    let Emit { key, press } = emit;
    Signal::Key { key, press }
}

/// A keyboard without rules is left alone: nothing would change but the risk.
fn has_rules(keymap: &Keymap, names: &[String]) -> bool {
    let fits = |pattern: &str| pattern == "*" || names.iter().any(|n| matches_pattern(n, pattern));
    keymap.blocks.iter().any(|b| fits(&b.pattern))
}
