//! How keyboards go back to the other programs, with no key left down.

use keyrx_engine::{Micros, Silent};
use keyrx_journal::{Event as Kept, What};

use crate::board::Hold;
use crate::os::{Event, KeyboardId, Os, OsError, Signal, State};

use super::{signal_of, Remap};

impl<O: Os> Remap<O> {
    pub(super) fn let_go(&mut self, id: KeyboardId) -> Result<(), OsError> {
        let last = self.os.let_go(id);
        let typed = self.after(id, last);
        self.os.is_given_back();
        typed
    }

    /// After a keyboard was given back: its last keys, and no key stays down.
    fn after(&mut self, id: KeyboardId, last: Vec<(Micros, Signal)>) -> Result<(), OsError> {
        let mut typed = Ok(());
        for (at, signal) in last {
            typed = typed.and(self.input(at, id, signal));
        }
        let released = typed.and(self.release_what_it_held(self.os.now(), id));
        if let Some(board) = self.board(id) {
            board.hold = Hold::Untouched;
            board.down.clear();
        }
        released
    }

    /// Gives all keyboards back, and returns the last keys of each.
    fn free_all(&mut self) -> Vec<(KeyboardId, Vec<(Micros, Signal)>)> {
        let ids: Vec<_> = self.boards.iter().map(|b| b.keyboard.id).collect();
        let free = |id| (id, self.os.let_go(id));
        ids.into_iter().map(free).collect()
    }

    /// Gives all keyboards back. What no other program got, first `rest` and
    /// then what was not read yet, is typed as it is, without any rule.
    pub fn let_go_plain(&mut self, rest: &[Event]) -> Result<(), OsError> {
        let input = |event: &Event| match *event {
            Event::Input {
                at,
                keyboard,
                signal,
            } => Some((at, keyboard, signal)),
            _ => None,
        };
        let mut plain: Vec<_> = rest.iter().filter_map(input).collect();
        for (id, last) in self.free_all() {
            plain.extend(last.into_iter().map(|(at, signal)| (at, id, signal)));
        }
        plain.retain(|(_, id, _)| self.is_held(*id));
        plain.sort_by_key(|(at, ..)| *at);
        let ids: Vec<_> = self.boards.iter().map(|b| b.keyboard.id).collect();
        let mut result = Ok(());
        for id in ids {
            result = result.and(self.after(id, Vec::new()));
        }
        self.retry_at = None;
        result = result.and(self.release_all());
        for (_, _, signal) in plain {
            // The others never saw the press of a key that was down before.
            if self.sent.makes_sense(signal) {
                result = result.and(self.send(&[signal]));
            }
        }
        result = result.and(self.release_all());
        self.os.is_given_back();
        result
    }

    /// Gives all keyboards back and leaves no key down.
    pub fn let_go_of_all(&mut self) -> Result<(), OsError> {
        // First of all the keyboards work again, whatever fails after that.
        let mut result = Ok(());
        for (id, last) in self.free_all() {
            result = result.and(self.after(id, last));
        }
        self.retry_at = None;
        result = result.and(self.release_all());
        self.os.is_given_back();
        result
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
}

fn unnamed_up(code: u32) -> Signal {
    let state = State::Up;
    Signal::Unnamed { code, state }
}
