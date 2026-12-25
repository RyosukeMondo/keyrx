//! Keyboards, engine and output: from a pressed key to a sent one.

use std::sync::Arc;

use keyrx_engine::{matches_pattern, DeviceId, Emit, Engine, Key, Keymap, Micros, Silent};
use keyrx_journal::{Event as Kept, InputMethod, Recorder, Recording, Reveals, What};

use crate::choice::Choice;
use crate::os::{Keyboard, KeyboardId, Os, OsError, Signal, State, Taken};
use crate::protocol::{Device, DeviceState};
use crate::sent::Sent;

/// The recorder keeps this many events, none older than this.
const MOST: usize = 4_000;
const AGE: Micros = 120_000_000;

/// How long after a failure a keyboard is tried again.
const RETRY: Micros = 2_000_000;

#[derive(Debug)]
enum Hold {
    Untouched,
    Waiting,
    /// Taken, and known to the engine by this id.
    Held(DeviceId),
    Failed(String),
}

#[derive(Debug)]
struct Board {
    keyboard: Keyboard,
    /// Whether no other keyrx uses it; `None`: not asked yet.
    mine: Option<bool>,
    hold: Hold,
    /// Keys that are down, by what the keyboard says.
    down: Vec<Key>,
    /// Keys that went down under another keymap: their release means nothing
    /// to this one.
    stale: Vec<Key>,
    unnamed_down: Vec<u32>,
}

pub struct Remap<O> {
    pub os: O,
    engine: Engine,
    recorder: Recorder,
    recording: bool,
    sent: Sent,
    boards: Vec<Board>,
    input_method: InputMethod,
    /// The application in front.
    app: Vec<String>,
    retry_at: Option<Micros>,
}

impl<O: Os> Remap<O> {
    pub fn new(os: O) -> Self {
        Self {
            os,
            engine: Engine::new(Arc::default()),
            recorder: Recorder::default(),
            recording: false,
            sent: Sent::default(),
            boards: Vec::new(),
            input_method: InputMethod::default(),
            app: Vec::new(),
            retry_at: None,
        }
    }

    /// From now on `keymap` applies. Everything held is released first.
    pub fn set_keymap(&mut self, keymap: Arc<Keymap>) -> Result<(), OsError> {
        self.release_all()?;
        self.engine = Engine::new(keymap);
        let now = self.os.now();
        let InputMethod { on, language } = &self.input_method;
        self.engine
            .set_ime(now, *on, language, &mut Vec::new(), &mut Silent);
        self.engine
            .set_app(now, &self.app, &mut Vec::new(), &mut Silent);
        for board in &mut self.boards {
            if let Hold::Held(device) = &mut board.hold {
                *device = self.engine.attach(board.keyboard.names.clone());
                board.stale.clone_from(&board.down);
            }
        }
        if self.recording {
            self.recorder.start(&self.engine, MOST, AGE);
        }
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
                self.boards.push(Board {
                    keyboard,
                    mine: None,
                    hold: Hold::Untouched,
                    down: Vec::new(),
                    stale: Vec::new(),
                    unnamed_down: Vec::new(),
                });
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
                    let why = "another keyrx uses it: stop that one, then `keyrx resume`";
                    board.hold = Hold::Failed(why.into());
                }
                Err(OsError(why)) => {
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
                self.recorder.attach(names.clone());
                board.down.clear();
                board.stale.clear();
                Hold::Held(self.engine.attach(names))
            }
            Ok(Taken::KeysDown) => Hold::Waiting,
            Err(OsError(why)) => {
                self.retry_at = Some(now.saturating_add(RETRY));
                Hold::Failed(why)
            }
        };
    }

    fn let_go(&mut self, id: KeyboardId) -> Result<(), OsError> {
        // First of all the keyboard works again, whatever fails after that.
        self.os.let_go(id);
        let released = self.release_what_it_held(self.os.now(), id);
        if let Some(board) = self.board(id) {
            board.hold = Hold::Untouched;
            board.down.clear();
        }
        released
    }

    /// Gives all keyboards back and leaves no key down.
    pub fn let_go_of_all(&mut self) -> Result<(), OsError> {
        let ids: Vec<_> = self.boards.iter().map(|b| b.keyboard.id).collect();
        let mut result = Ok(());
        for id in ids {
            result = result.and(self.let_go(id));
        }
        self.retry_at = None;
        result.and(self.release_all())
    }

    /// The keyboard is gone, with everything it held.
    pub fn unplugged(&mut self, at: Micros, id: KeyboardId) -> Result<(), OsError> {
        self.release_what_it_held(at, id)?;
        self.boards.retain(|b| b.keyboard.id != id);
        Ok(())
    }

    fn release_what_it_held(&mut self, at: Micros, id: KeyboardId) -> Result<(), OsError> {
        let Some(board) = self.board(id) else {
            return Ok(());
        };
        let unnamed = std::mem::take(&mut board.unnamed_down);
        let mut signals: Vec<Signal> = unnamed.into_iter().map(unnamed_up).collect();
        if let Hold::Held(device) = board.hold {
            let mut out = Vec::new();
            self.engine.detach(at, device, &mut out, &mut Silent);
            let keyboard = device.0;
            let what = What::Unplugged { keyboard };
            self.recorder.see(Kept { at, what });
            signals.extend(out.into_iter().map(signal_of));
        }
        self.send(&signals)
    }

    /// Releases everything the computer believes to be down.
    pub fn release_all(&mut self) -> Result<(), OsError> {
        let releases = self.sent.release_all();
        for board in &mut self.boards {
            board.unnamed_down.clear();
        }
        if releases.is_empty() {
            return Ok(());
        }
        self.os.send(&releases)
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
        self.recorder.see(Kept {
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
        self.recorder.passes(now);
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

    /// Starts to record, or stops and forgets.
    pub fn record(&mut self, on: bool) {
        self.recording = on;
        if on {
            self.recorder.start(&self.engine, MOST, AGE);
        } else {
            self.recorder.stop();
        }
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn recorded(&self, reveals: Reveals) -> Option<Recording> {
        self.recording.then(|| self.recorder.take(reveals))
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
        let device = |board: &Board| {
            let (state, problem) = match &board.hold {
                Hold::Held(_) => (DeviceState::Held, None),
                Hold::Waiting => (DeviceState::WaitingForKeysUp, None),
                Hold::Failed(why) => (DeviceState::Failed, Some(why.clone())),
                Hold::Untouched if choice.takes(&board.keyboard.name) => {
                    (DeviceState::Untouched, None)
                }
                Hold::Untouched => (DeviceState::NotChosen, None),
            };
            Device {
                name: board.keyboard.name.clone(),
                state,
                problem,
            }
        };
        self.boards.iter().map(device).collect()
    }

    /// Another application is in front.
    pub fn set_app(&mut self, names: Vec<String>) -> Result<(), OsError> {
        let (at, mut out) = (self.os.now(), Vec::new());
        self.engine.set_app(at, &names, &mut out, &mut Silent);
        self.app.clone_from(&names);
        let what = What::App(names);
        self.recorder.see(Kept { at, what });
        self.emit(&out)
    }

    /// Whether a key is down on any keyboard that is held.
    pub fn any_down(&self) -> bool {
        let is_down = |b: &Board| !b.down.is_empty() || !b.unnamed_down.is_empty();
        self.boards.iter().any(is_down)
    }

    /// The input method was switched.
    pub fn set_input_method(&mut self, new: InputMethod) -> Result<(), OsError> {
        let (at, mut out) = (self.os.now(), Vec::new());
        self.engine
            .set_ime(at, new.on, &new.language, &mut out, &mut Silent);
        self.input_method.clone_from(&new);
        let what = What::InputMethod(new);
        self.recorder.see(Kept { at, what });
        self.emit(&out)
    }
}

fn signal_of(emit: Emit) -> Signal {
    let Emit { key, press } = emit;
    Signal::Key { key, press }
}

fn unnamed_up(code: u32) -> Signal {
    let state = State::Up;
    Signal::Unnamed { code, state }
}

/// A keyboard without rules is left alone: nothing would change but the risk.
fn has_rules(keymap: &Keymap, names: &[String]) -> bool {
    let fits = |pattern: &str| pattern == "*" || names.iter().any(|n| matches_pattern(n, pattern));
    keymap.blocks.iter().any(|b| fits(&b.pattern))
}
