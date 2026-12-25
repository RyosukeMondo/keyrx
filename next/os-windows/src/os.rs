//! The [`Os`] of Windows, without a call to Windows.

use std::sync::Arc;

use keyrx_engine::{Key, Micros};
use keyrx_host::os::{Event, Keyboard, KeyboardId, Os, OsError, Signal, State, Taken, Waker};

use crate::board::Board;
use crate::check::{Check, Facts, Todo};
use crate::front::Front;
use crate::gate::{Kind, Stroke};
use crate::keys::Place;
use crate::machine::{Machine, Press};
use crate::marks::Marks;
use crate::output::Output;

/// The name of the one keyboard there is for the host.
pub const ALL: &str = "All keyboards";

/// How soon a release that Windows did not take is tried again.
const AGAIN: Micros = 100_000;

pub struct Windows<M> {
    machine: M,
    front: Arc<Front>,
    marks: Box<dyn Marks>,
    output: Output,
    /// The host gets a new number whenever releases may have been missed: for
    /// it the keyboard was unplugged and plugged in again.
    id: KeyboardId,
    hooked: bool,
    check: Check,
    /// How often Windows had taken the hook away.
    set_again: u32,
}

impl<M: Machine> Windows<M> {
    pub fn new(
        machine: M,
        front: Arc<Front>,
        board: &'static Board,
        marks: Box<dyn Marks>,
    ) -> Self {
        Self {
            machine,
            front,
            marks,
            output: Output::new(board),
            id: KeyboardId(0),
            hooked: false,
            check: Check::default(),
            set_again: 0,
        }
    }

    fn event(&self, stroke: Stroke) -> Event {
        let press = stroke.kind == Kind::Down;
        let signal = match stroke.place.key() {
            Some(key) => Signal::Key { key, press },
            None => Signal::Unnamed {
                code: stroke.place.0.into(),
                state: match stroke.kind {
                    Kind::Down => State::Down,
                    Kind::Up => State::Up,
                    Kind::Again => State::Repeat,
                },
            },
        };
        Event::Input {
            at: stroke.at,
            // There is one for all until a driver marks them.
            keyboard: self.id,
            signal,
        }
    }

    fn start_again(&mut self, now: Micros, events: &mut Vec<Event>) {
        let (at, keyboard) = (now, self.id);
        self.id = KeyboardId(self.id.0.wrapping_add(1));
        events.push(Event::Unplugged { at, keyboard });
        events.push(Event::KeyboardsChanged);
    }

    fn unhook_if_idle(&mut self) {
        if self.hooked && self.front.lock().gate.is_idle() {
            self.hooked = self.machine.hook(false).is_err();
            self.check.restart();
        }
    }

    /// Safety layer 7.
    fn look_after_the_hook(&mut self) -> Result<(), OsError> {
        if !self.hooked || self.output.blind {
            self.check.restart();
            return Ok(());
        }
        let (now, seen) = (self.machine.now(), self.front.seen());
        let used = self.machine.used();
        match self.check.look(Facts { now, seen, used }) {
            Todo::Nothing => {}
            Todo::Ask if self.machine.ask_hook() => {}
            // Another desktop is there.
            Todo::Ask => self.check.restart(),
            Todo::SetAgain => {
                self.set_again += 1;
                self.machine.hook(false)?;
                self.machine.hook(true)?;
                self.front.lock().lost_sight = true;
            }
        }
        Ok(())
    }
}

impl<M: Machine> Os for Windows<M> {
    fn now(&self) -> Micros {
        self.machine.now()
    }

    fn waker(&self) -> Waker {
        self.machine.waker()
    }

    fn keyboards(&mut self) -> Result<Vec<Keyboard>, OsError> {
        Ok(vec![the_one(self.id)])
    }

    fn claim(&mut self, _: KeyboardId) -> Result<bool, OsError> {
        self.machine.claim()
    }

    fn take(&mut self, id: KeyboardId) -> Result<Taken, OsError> {
        if id != self.id {
            return Err(OsError("it is gone".into()));
        }
        self.machine.hook(true)?;
        self.hooked = true;
        // What keyrx itself holds is not held by a hand.
        let ours = self.output.board();
        let down = self.machine.down();
        let down = down.into_iter().filter(|place| !ours.is_held(*place));
        self.front.lock().gate.take(down, self.machine.now());
        Ok(Taken::Yes)
    }

    /// The strokes that were not fetched yet could be returned here; now they
    /// are lost: see [`crate::gate::Gate::let_go`].
    fn let_go(&mut self, id: KeyboardId) -> Vec<(Micros, Signal)> {
        if id == self.id {
            self.front.lock().gate.let_go();
        }
        Vec::new()
    }

    fn wait(&mut self, until: Option<Micros>, events: &mut Vec<Event>) -> Result<Micros, OsError> {
        self.unhook_if_idle();
        self.look_after_the_hook()?;
        self.output.settle(&mut self.machine);
        let nothing = {
            let inner = self.front.lock();
            !inner.gate.has_strokes() && !inner.lost_sight && !inner.gate.gave_up()
        };
        if nothing {
            let soon = self.machine.now().saturating_add(AGAIN);
            let soon = self.output.is_owing().then_some(soon);
            let due = until.into_iter().chain(soon).chain(self.check.next());
            self.machine.sleep(due.min());
        }
        let (now, strokes, oldest) = {
            let mut inner = self.front.lock();
            let now = self.machine.now();
            self.output.blind = inner.blind;
            if inner.lost_sight || inner.gate.gave_up() {
                inner.lost_sight = false;
                inner.gate.forget();
                drop(inner);
                self.start_again(now, events);
                return Ok(now);
            }
            (now, inner.gate.fetch(), inner.gate.oldest())
        };
        for stroke in strokes {
            if stroke.kind == Kind::Again && stroke.place.key().is_some() {
                self.output.again(&mut self.machine);
            } else {
                events.push(self.event(stroke));
            }
        }
        Ok(oldest.map_or(now, |oldest| oldest.min(now)))
    }

    fn send(&mut self, signals: &[Signal]) -> Result<(), OsError> {
        let presses: Vec<Press> = signals.iter().filter_map(|s| press_of(*s)).collect();
        if presses.is_empty() {
            return Ok(());
        }
        self.output.send(&mut self.machine, &presses);
        Ok(())
    }

    fn one_for_all(&self) -> Option<&'static str> {
        self.marks.why_not()
    }

    fn notes(&self) -> Vec<String> {
        let blind = "a window of an administrator is in front: Windows hides its keys from \
                     keyrx, so they type as they are printed";
        let again = "Windows had taken the keyboard hook away, and it was set again";
        let blind = self.output.blind.then(|| blind.to_owned());
        let again = (self.set_again > 0).then(|| format!("{again} ({} times)", self.set_again));
        blind.into_iter().chain(again).collect()
    }
}

/// The keyboard that stands for all. It has no name that a pattern could fit,
/// so only rules for every keyboard apply.
#[must_use]
pub fn the_one(id: KeyboardId) -> Keyboard {
    Keyboard {
        id,
        name: ALL.to_owned(),
        names: Vec::new(),
    }
}

/// `None`: Windows has no such key.
fn press_of(signal: Signal) -> Option<Press> {
    let key = |key: Key, down| Place::of_key(key).map(|place| Press { place, down });
    match signal {
        Signal::Key { key: k, press } => key(k, press),
        Signal::Unnamed { code, state } => Some(Press {
            place: Place(u16::try_from(code).ok()?),
            down: state != State::Up,
        }),
        Signal::Motion { .. } => None,
    }
}
