//! The [`Os`] of macOS, without a call to macOS.

use std::sync::Arc;

use keyrx_engine::{matches_pattern, Key, Micros};
use keyrx_host::os::{Event, Keyboard, KeyboardId, Os, OsError, Signal, State, Taken, Waker};
use keyrx_host::protocol::Reason;

use crate::board::Board;
use crate::front::Front;
use crate::gate::{Around, Stroke};
use crate::keys::Place;
use crate::machine::{Codes, Machine};
use crate::output::Output;
use crate::roster::Slot;
use crate::sight::View;

/// How often it looks whether macOS hides keys. It is told of nothing.
const LOOK: Micros = 250_000;
/// The same while it does: the rules should be back soon after a password.
const LOOK_BLIND: Micros = 100_000;

pub struct MacOs<M: Machine> {
    machine: M,
    front: Arc<Front>,
    output: Output,
    tapped: bool,
    /// No other keyrx has the keyboards.
    claimed: bool,
    /// Other keyboards are taken than those whose keys are borrowed.
    codes_are_old: bool,
    /// Keyboards that went, and the host was not told yet.
    gone: Vec<Slot>,
    view: View,
    look_at: Micros,
}

impl<M: Machine> MacOs<M> {
    /// Takes nothing. What a keyrx before this one borrowed goes back.
    pub fn new(mut machine: M, front: Arc<Front>, board: &'static Board) -> Self {
        let is_alone = machine.claim() == Ok(true);
        let plugged = machine.keyboards(if is_alone {
            &Codes::Own
        } else {
            &Codes::Untouched
        });
        machine.unclaim();
        front.lock().roster.change(plugged);
        Self {
            machine,
            front,
            output: Output::new(board),
            tapped: false,
            claimed: false,
            codes_are_old: false,
            gone: Vec::new(),
            view: View::default(),
            look_at: 0,
        }
    }

    fn event(stroke: Stroke) -> (Micros, Signal) {
        let press = stroke.down;
        let signal = match stroke.place.key() {
            Some(key) => Signal::Key { key, press },
            None => Signal::Unnamed {
                code: stroke.place.0.into(),
                state: if press { State::Down } else { State::Up },
            },
        };
        (stroke.at, signal)
    }

    fn around(&self) -> Around {
        self.front.lock().gate.around()
    }

    /// The clicks of the mouse need to know, too.
    fn say_what_is_held(&self) {
        self.front.hold(self.output.flags(0));
    }

    /// Sets the tap or takes it away, and with it the codes that are borrowed.
    fn tap(&mut self, on: bool) -> Result<(), OsError> {
        if on == self.tapped {
            return Ok(());
        }
        if on {
            self.machine.tap(true)?;
        }
        self.tapped = on;
        if on {
            self.look();
        } else {
            self.give_codes();
            self.machine.tap(false)?;
            // What passes from now on is not seen, releases neither.
            self.front.lock().gate.forget();
        }
        Ok(())
    }

    /// Only where and while keyrx gets the keys: else they have to do what is
    /// printed on them, also in the field for a password.
    fn codes(&self) -> Codes {
        if !self.claimed {
            return Codes::Untouched;
        }
        if !self.tapped || self.view.is_blind() {
            return Codes::Own;
        }
        let inner = self.front.lock();
        Codes::Borrowed(inner.roster.senders(|slot| inner.gate.has(slot)))
    }

    /// Looks at the keyboards that are there, too.
    fn give_codes(&mut self) {
        self.codes_are_old = false;
        let plugged = self.machine.keyboards(&self.codes());
        let mut inner = self.front.lock();
        let gone = inner.roster.change(plugged);
        gone.iter().for_each(|slot| inner.gate.unplugged(*slot));
        // Its first key may have come before it was known.
        inner.lost_sight |= !gone.is_empty() && inner.gate.holds_of(inner.roster.rest());
        self.gone.extend(gone);
    }

    fn look(&mut self) {
        let view = self.machine.look();
        let lost = view.lost_sight_since(&self.view);
        let blind = view.is_blind();
        let changed = blind != self.view.is_blind();
        self.output.caps_lock = view.caps_lock;
        self.output.blind = blind;
        let every = if blind { LOOK_BLIND } else { LOOK };
        self.look_at = self.machine.now().saturating_add(every);
        self.view = view;
        // Before the first key is stopped: what is stopped until the host hears
        // of the change is lost.
        if changed {
            self.give_codes();
        }
        let mut inner = self.front.lock();
        inner.blind = blind;
        inner.lost_sight |= lost;
    }

    fn look_around(&mut self) -> Result<(), OsError> {
        if !self.tapped || self.machine.now() < self.look_at {
            return Ok(());
        }
        self.look();
        if !self.view.allowed {
            // A tap that is not allowed any more must not stay: it would hold
            // up every key. The host then hears why it cannot take them.
            self.front.lock().gate.forget();
            self.tap(false)?;
            self.front.lock().lost_sight = true;
        } else if !self.view.tap_works {
            self.machine.tap(true)?;
        }
        Ok(())
    }

    /// Whenever releases may have been missed, every keyboard gets a new
    /// number: for the host it was unplugged and plugged in again, so the host
    /// sends the releases of all it held. `false`: nothing happened.
    fn keyboards_changed(&mut self, now: Micros, events: &mut Vec<Event>) -> bool {
        let mut inner = self.front.lock();
        if inner.lost_sight || inner.gate.gave_up() {
            inner.lost_sight = false;
            inner.gate.forget();
            // Perhaps the tap is off: it is looked at before the next key.
            self.look_at = 0;
            self.gone.extend(inner.roster.renew());
            drop(inner);
        } else if inner.plugged && !inner.gate.has_strokes() {
            inner.plugged = false;
            drop(inner);
            self.give_codes();
        } else if self.gone.is_empty() {
            return false;
        }
        let ids = self.gone.drain(..).map(|slot| KeyboardId(slot.0));
        events.extend(ids.map(|keyboard| Event::Unplugged { at: now, keyboard }));
        events.push(Event::KeyboardsChanged);
        true
    }

    fn is_news(&self) -> bool {
        let inner = self.front.lock();
        !self.gone.is_empty()
            || inner.gate.has_strokes()
            || inner.lost_sight
            || inner.gate.gave_up()
            || inner.plugged
    }
}

/// The host has released every key by then.
impl<M: Machine> Drop for MacOs<M> {
    fn drop(&mut self) {
        let _ = self.tap(false);
    }
}

impl<M: Machine> Os for MacOs<M> {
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
        self.claimed = self.machine.claim()?;
        Ok(self.claimed)
    }

    fn take(&mut self, id: KeyboardId) -> Result<Taken, Reason> {
        let is_it = |keyboard: &Keyboard| keyboard.id == id;
        if !self.front.lock().roster.keyboards().iter().any(is_it) {
            return Err(Reason::Gone);
        }
        self.tap(true)?;
        // What keyrx itself holds is not held by a hand.
        let ours = self.output.board();
        let down = self.machine.down().into_iter();
        let down = down.filter(|place| !ours.is_held(*place));
        self.front.lock().gate.take(Slot(id.0), down);
        self.codes_are_old = true;
        Ok(Taken::Yes)
    }

    fn let_go(&mut self, id: KeyboardId) -> Vec<(Micros, Signal)> {
        let last = self.front.lock().gate.let_go(Slot(id.0));
        self.codes_are_old = true;
        last.into_iter().map(Self::event).collect()
    }

    fn wait(&mut self, until: Option<Micros>, events: &mut Vec<Event>) -> Result<Micros, OsError> {
        if self.tapped && self.front.lock().gate.is_idle() {
            self.tap(false)?;
        }
        self.look_around()?;
        if self.tapped && self.codes_are_old {
            self.give_codes();
        }
        self.output.settle(&mut self.machine);
        if !self.is_news() {
            let look = self.tapped.then_some(self.look_at);
            let due = until.into_iter().chain(look).chain(self.output.next());
            self.machine.sleep(due.min());
        }
        let now = self.machine.now();
        if self.keyboards_changed(now, events) {
            return Ok(now);
        }
        let (now, strokes) = {
            let mut inner = self.front.lock();
            (self.machine.now(), inner.gate.fetch())
        };
        if strokes.is_empty() {
            let around = self.around();
            self.output.again(&mut self.machine, around);
        }
        for stroke in strokes {
            let keyboard = KeyboardId(stroke.from.0);
            let (at, signal) = Self::event(stroke);
            events.push(Event::Input {
                at,
                keyboard,
                signal,
            });
        }
        Ok(now)
    }

    fn send(&mut self, signals: &[Signal]) -> Result<(), OsError> {
        let around = self.around();
        let keys = signals.iter().filter_map(|signal| place_of(*signal));
        self.output.send(&mut self.machine, around, keys);
        self.say_what_is_held();
        Ok(())
    }

    fn why_off(&self, pattern: &str) -> Option<Reason> {
        if pattern == "*" {
            return None;
        }
        let inner = self.front.lock();
        let fits = |names: &[String]| names.iter().any(|n| matches_pattern(n, pattern));
        let known = inner.roster.keyboards();
        let is_there = known.iter().any(|keyboard| fits(&keyboard.names));
        (is_there && inner.roster.is_unsure()).then(|| {
            Reason::other(
                "macOS did not say which keyboard the latest key came from, so only rules for all \
                 keyboards apply to it",
            )
        })
    }

    fn hidden_by(&self) -> Option<String> {
        let hidden = self.tapped && self.view.secure_input;
        hidden.then(|| self.view.secure_by.clone().unwrap_or_default())
    }

    fn notes(&self) -> Vec<Reason> {
        let mut notes: Vec<String> = Vec::new();
        let view = &self.view;
        if self.tapped && view.secure_input {
            let by = view.secure_by.as_deref().unwrap_or("a program");
            notes.push(format!(
                "{by} asks for a password (Secure Input): macOS hides all keys from keyrx, so \
                 they type as they are printed. If nothing asks for one, quit and open {by}"
            ));
        }
        if self.tapped && self.front.lock().roster.is_unsure() {
            notes.push(
                "macOS did not say which keyboard the latest key came from; rules for one \
                 keyboard, and CapsLock with them, may not work"
                    .into(),
            );
        }
        let times = self.front.times_switched_off();
        if times > 0 {
            notes.push(format!(
                "macOS had switched the keyboard tap off, and it was switched on again \
                 ({times} times)"
            ));
        }
        notes.into_iter().map(Reason::other).collect()
    }
}

/// `None`: macOS has no such key.
fn place_of(signal: Signal) -> Option<(Place, bool)> {
    let of = |key: Key, down| Place::of_key(key).map(|place| (place, down));
    match signal {
        Signal::Key { key, press } => of(key, press),
        Signal::Unnamed { code, state } => {
            Some((Place(u16::try_from(code).ok()?), state != State::Up))
        }
        Signal::Motion { .. } => None,
    }
}
