//! The [`Os`] of Windows, without a call to Windows.

use std::sync::Arc;

use keyrx_engine::{matches_pattern, Key, Micros};
use keyrx_host::os::{Event, Keyboard, KeyboardId, Os, OsError, Signal, State, Taken, Waker};
use keyrx_host::protocol::Reason;

use crate::board::Board;
use crate::check::{Check, Facts, Todo};
use crate::drivers::Seen;
use crate::front::Front;
use crate::gate::{Kind, Stroke};
use crate::keys::Place;
use crate::machine::{Machine, Press};
use crate::output::Output;
use crate::roster::Slot;

/// How soon a release that Windows did not take is tried again.
const AGAIN: Micros = 100_000;
/// How often it looks around by itself.
const LOOK: Micros = 250_000;

pub struct Windows<M> {
    machine: M,
    front: Arc<Front>,
    /// What the drivers said last.
    seen: Seen,
    output: Output,
    hooked: bool,
    check: Check,
    look_at: Micros,
    /// How often Windows had taken the hook away.
    set_again: u32,
}

impl<M: Machine> Windows<M> {
    /// `seen`: what the drivers say at the start.
    pub fn new(mut machine: M, front: Arc<Front>, board: &'static Board, seen: Seen) -> Self {
        let blind = machine.look_around();
        {
            let mut inner = front.lock();
            inner.change(&seen);
            inner.blind = blind;
        }
        Self {
            machine,
            front,
            seen,
            output: Output::new(board, blind),
            hooked: false,
            check: Check::default(),
            look_at: 0,
            set_again: 0,
        }
    }

    fn signal(stroke: Stroke) -> Signal {
        let press = stroke.kind == Kind::Down;
        match stroke.place.key() {
            Some(key) => Signal::Key { key, press },
            None => Signal::Unnamed {
                code: stroke.place.0.into(),
                state: match stroke.kind {
                    Kind::Down => State::Down,
                    Kind::Up => State::Up,
                    Kind::Again => State::Repeat,
                },
            },
        }
    }

    fn event(stroke: Stroke) -> Event {
        Event::Input {
            at: stroke.at,
            keyboard: KeyboardId(stroke.from.0),
            signal: Self::signal(stroke),
        }
    }

    /// Whenever releases may have been missed, every keyboard gets a new
    /// number: for the host it was unplugged and plugged in again, so the host
    /// sends the releases of all it held. Windows may not take them, see
    /// [`Output::settle`].
    fn gone(at: Micros, slots: Vec<Slot>, events: &mut Vec<Event>) {
        let ids = slots.into_iter().map(|slot| KeyboardId(slot.0));
        events.extend(ids.map(|keyboard| Event::Unplugged { at, keyboard }));
        events.push(Event::KeyboardsChanged);
    }

    /// What was typed before the hook lost its sight comes first, or it would be
    /// lost. What repeats does not matter any more.
    fn unread(&self) -> Vec<Event> {
        let mut inner = self.front.lock();
        let mut strokes = Vec::new();
        while inner.lost_sight && inner.gate.has_strokes() {
            strokes.extend(inner.gate.fetch());
        }
        strokes.retain(|stroke| stroke.kind != Kind::Again);
        strokes.into_iter().map(Self::event).collect()
    }

    /// `false`: nothing happened to the keyboards.
    fn keyboards_changed(&mut self, now: Micros, events: &mut Vec<Event>) -> bool {
        let mut inner = self.front.lock();
        // What was typed before comes first.
        let calm = !inner.gate.has_strokes();
        let slots = if inner.lost_sight || inner.gate.gave_up() {
            inner.lost_sight = false;
            inner.renew()
        } else if let Some(seen) = calm.then(|| inner.seen.take()).flatten() {
            if seen == self.seen {
                return false;
            }
            let gone = inner.change(&seen);
            self.seen = seen;
            gone
        } else {
            return false;
        };
        drop(inner);
        Self::gone(now, slots, events);
        true
    }

    fn unhook_if_idle(&mut self) {
        if self.hooked && self.front.lock().gate.is_idle() {
            self.hooked = self.machine.hook(false).is_err();
            if !self.hooked {
                // From here on keys move that it does not see.
                self.front.lock().gate.is_blind();
            }
            self.check.restart();
        }
    }

    /// Everything about lost keys hangs on knowing which window is in front, so
    /// it does not depend on news from Windows alone.
    fn look_around(&mut self) {
        let now = self.machine.now();
        if self.looks() && now >= self.look_at {
            self.look_at = now.saturating_add(LOOK);
            self.machine.look_around();
        }
        self.output.blind = self.front.lock().blind;
    }

    fn looks(&self) -> bool {
        self.hooked || self.output.has_owed()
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
        Ok(self.front.lock().roster.keyboards())
    }

    fn claim(&mut self, _: KeyboardId) -> Result<bool, Reason> {
        Ok(self.machine.claim()?)
    }

    fn take(&mut self, id: KeyboardId) -> Result<Taken, Reason> {
        let is_it = |keyboard: &Keyboard| keyboard.id == id;
        if !self.front.lock().roster.keyboards().iter().any(is_it) {
            return Err(Reason::Gone);
        }
        self.machine.hook(true)?;
        self.hooked = true;
        // What keyrx itself holds is not held by a hand.
        let ours = self.output.board();
        let down = self.machine.down();
        self.front.caps.begins(&down);
        let down = down.into_iter().filter(|place| !ours.is_held(*place));
        let now = self.machine.now();
        // Whatever is down now went down before the last use, or with it.
        let time = self.machine.used();
        self.front.lock().gate.take(Slot(id.0), down, (now, time));
        Ok(Taken::Yes)
    }

    fn let_go(&mut self, id: KeyboardId) -> Vec<(Micros, Signal)> {
        let last = self.front.lock().gate.let_go(Slot(id.0));
        // No key repeats any more: its end comes at once.
        let typed = last.into_iter().filter(|stroke| stroke.kind != Kind::Again);
        let named = |stroke: Stroke| (stroke.at, Self::signal(stroke));
        typed.map(named).collect()
    }

    /// Keys that came while the host sent the older ones are sent behind them, as
    /// they are printed. When none is left, the next one passes.
    fn is_given_back(&mut self) {
        let mut down: Vec<Place> = Vec::new();
        loop {
            let came = self.front.lock().gate.closes(&down);
            let Some(came) = came else { break };
            for Stroke { place, kind, .. } in came {
                // A key that the rules held was released already: neither its
                // repeat nor its release is news. Its next press is.
                let was_down = down.contains(&place);
                if was_down != (kind != Kind::Down) {
                    continue;
                }
                match kind {
                    Kind::Down => down.push(place),
                    Kind::Up => down.retain(|key| *key != place),
                    Kind::Again => {}
                }
                let is_down = kind != Kind::Up;
                let press = Press {
                    place,
                    down: is_down,
                };
                self.output.send(&mut self.machine, &[press]);
            }
        }
        self.output.hand_over(&down);
    }

    fn wait(&mut self, until: Option<Micros>, events: &mut Vec<Event>) -> Result<Micros, OsError> {
        self.unhook_if_idle();
        self.look_around();
        self.look_after_the_hook()?;
        self.output.settle(&mut self.machine);
        let nothing = {
            let inner = self.front.lock();
            let changed = inner.lost_sight || inner.gate.gave_up() || inner.seen.is_some();
            !inner.gate.has_strokes() && !changed
        };
        if nothing {
            let soon = self.machine.now().saturating_add(AGAIN);
            let soon = self.output.is_owing().then_some(soon);
            let look = self.looks().then_some(self.look_at);
            let due = until.into_iter().chain(soon).chain(look);
            let due = due.chain(self.check.next());
            self.machine.sleep(due.min());
        }
        self.output.blind = self.front.lock().blind;
        let now = self.machine.now();
        events.extend(self.unread());
        if self.keyboards_changed(now, events) {
            return Ok(now);
        }
        let (now, strokes, oldest) = {
            let mut inner = self.front.lock();
            (self.machine.now(), inner.gate.fetch(), inner.gate.oldest())
        };
        for stroke in strokes {
            if stroke.kind == Kind::Again && stroke.place.key().is_some() {
                self.output.again(&mut self.machine);
            } else {
                events.push(Self::event(stroke));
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

    fn why_off(&self, pattern: &str) -> Option<Reason> {
        if let Some(why) = self.seen.why_none() {
            return Some(Reason::other(why));
        }
        let fits = |names: &[String]| names.iter().any(|n| matches_pattern(n, pattern));
        let inner = self.front.lock();
        let known = inner.roster.keyboards();
        // One of them is known for certain, so the rules do work.
        if known.iter().any(|keyboard| fits(&keyboard.names)) {
            return None;
        }
        let mut shared = inner.roster.shared();
        let shared = shared.any(|marked| fits(&marked.names));
        shared.then(|| {
            Reason::other(
                "two keyboards have the same number, so keys of one could be of the other",
            )
        })
    }

    fn stuck(&self) -> Vec<Key> {
        let stuck = self.output.stuck();
        stuck.filter_map(|(place, _)| place.key()).collect()
    }

    fn notes(&self) -> Vec<Reason> {
        let blind = "a window of an administrator is in front: Windows hides its keys from \
                     keyrx, so they type as they are printed, and so does a key that is still held";
        let again = "Windows had taken the keyboard hook away, and it was set again";
        let blind = self.output.blind.then(|| blind.to_owned());
        let stuck = self.output.stuck().map(|(_, name)| name);
        let stuck = stuck.collect::<Vec<_>>().join(" and the ");
        let stuck = (!stuck.is_empty()).then(|| {
            format!(
                "Windows may still hold the {stuck} for keyrx, because it takes no release here; \
                 press and release the real {stuck} once"
            )
        });
        let again = (self.set_again > 0).then(|| format!("{again} ({} times)", self.set_again));
        let inner = self.front.lock();
        let shared = inner
            .roster
            .shared()
            .filter_map(|m| m.names.first().cloned());
        let shared: Vec<_> = shared.collect();
        let shared = (!shared.is_empty()).then(|| {
            let names = shared.join("\", \"");
            format!(
                "not sure which is which, because their driver gives them one number: \"{names}\""
            )
        });
        let notes = self.seen.notes.iter().cloned();
        notes
            .chain(shared)
            .chain(blind)
            .chain(stuck)
            .chain(again)
            .map(Reason::other)
            .collect()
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
