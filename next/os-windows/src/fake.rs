//! A pretend Windows in memory, for tests: a keyboard, a hook, a desktop.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use keyrx_engine::Micros;
use keyrx_host::os::{OsError, Waker};

use crate::caps::ASK_FOR_RELEASE;
use crate::drivers::{Plugged, Theirs};
use crate::front::{Front, ASKS_FOR_RELEASE, OURS, QUESTION};
use crate::gate::Verdict;
use crate::keys::{Place, Raw, CAPS_LOCK, VK_CAPITAL};
use crate::machine::{Machine, Press};
use crate::sent::{arrow, Event};

#[derive(Debug, Default)]
struct World {
    now: Micros,
    hooked: bool,
    /// Another desktop is there, so nothing can be sent.
    locked: bool,
    /// A window of an administrator is in front.
    elevated: bool,
    /// The same, as far as keyrx was told.
    told: bool,
    typed: Vec<(Place, bool)>,
    down: Vec<Place>,
    another: bool,
    used: u32,
    /// Windows removed the hook and told nobody.
    hook_is_gone: bool,
    japanese: bool,
    /// Keys that hands or programs hold, whatever a hook did with them. The
    /// Japanese layout looks at these.
    raw: Vec<Place>,
    /// It decided at a press of `CapsLock` that this one is ordinary. So are
    /// all that follow, whoever sends them, until one goes up.
    tells_release: bool,
    /// The lamp of `CapsLock`, which only the ordinary key changes.
    lamp: bool,
    num_lock: bool,
    /// This Shift is up for a key of the number pad.
    lifted: Option<Place>,
    seen: Vec<Seen>,
}

/// What a program makes of a press: which Shift keys are down, and the key.
pub type Seen = (Vec<Place>, Place, u32);

/// Clones are the same computer. Its layout has `AltGr`.
#[derive(Clone, Debug, Default)]
pub struct Pc {
    world: Arc<Mutex<World>>,
    pub front: Arc<Front>,
}

impl World {
    fn arrive(&mut self, place: Place, raw: &Raw) {
        self.typed.push((place, raw.down));
        let was_down = self.down.contains(&place);
        self.down.retain(|p| *p != place);
        if raw.down && !raw.has_no_release() {
            self.lamp ^= raw.vk == VK_CAPITAL && !was_down;
            self.down.push(place);
        }
        if raw.down && !SHIFTS.contains(&place) {
            let mut shifts = self.down.clone();
            shifts.retain(|key| SHIFTS.contains(key));
            shifts.sort_unstable_by_key(|key| key.0);
            self.seen.push((shifts, place, raw.vk));
        }
    }
}

const LEFT_CTRL: Place = Place(0x1D);
const ALT_GR: Place = Place(0xE038);
const SHIFTS: [Place; 2] = [Place(0x2A), Place(0x36)];
const MADE_UP: u32 = 0x200;
/// Added to the arrow of a pretend number pad.
const DIGITS: u32 = 0x1000;

impl Pc {
    fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn pass(&self, time: Micros) {
        self.world().now += time;
    }

    /// The hook sees it, if there is one, and then perhaps the desktop.
    fn event(&self, raw: &Raw, arrives: Place) {
        let (hooked, now) = {
            let world = self.world();
            let there = world.hooked && !world.hook_is_gone;
            let sees = there && !world.locked && !world.elevated;
            (sees, world.now)
        };
        let ask = || self.ask_for_release();
        if !hooked || self.front.see(raw, || now, ask) == Verdict::Pass {
            self.world().arrive(arrives, raw);
        }
    }

    /// The Japanese layout of Windows, as seen in Windows 11: how `CapsLock`
    /// arrives. `None`: nobody hears of it.
    fn caps_lock(&self, down: bool) -> Option<u32> {
        const ALPHANUMERIC: u32 = 0xF0;
        let mut world = self.world();
        let is_down = |keys: &[u16]| world.raw.iter().any(|p| keys.contains(&p.0));
        let hides = is_down(&[0x1D, 0xE01D, 0x38, 0xE038]);
        let tells = is_down(&[0x2A, 0x36]) && !hides;
        if !world.japanese {
            return Some(VK_CAPITAL);
        }
        if down {
            world.tells_release |= tells;
            let ordinary = world.tells_release;
            return Some(if ordinary { VK_CAPITAL } else { ALPHANUMERIC });
        }
        (std::mem::take(&mut world.tells_release) && !hides).then_some(VK_CAPITAL)
    }

    fn move_raw(&self, place: Place, down: bool) {
        let mut world = self.world();
        world.raw.retain(|p| *p != place);
        if down {
            world.raw.push(place);
        }
    }

    /// What a hook gets for a key; `None`: nothing.
    fn raw(&self, event: &Event) -> Option<Raw> {
        let (Press { place, down }, extra) = (event.press, event.extra);
        let send = place.send();
        let vk = match (event.vk, place) {
            (Some(vk), _) => vk.into(),
            (_, CAPS_LOCK) => self.caps_lock(down)?,
            (_, place) if place.is_on_the_pad() => {
                let world = self.world();
                let digits = world.num_lock && world.lifted.is_none();
                let digits = if digits { DIGITS } else { 0 };
                u32::from(arrow(place).unwrap_or(0)) + digits
            }
            _ => send.vk.into(),
        };
        Some(Raw {
            scan: send.scan.into(),
            vk,
            extended: send.extended,
            down,
            injected: extra == OURS || extra == ASKS_FOR_RELEASE,
            extra,
        })
    }

    fn ask_for_release(&self) {
        for press in ASK_FOR_RELEASE {
            self.strike(&Event::hidden(press, ASKS_FOR_RELEASE));
        }
    }

    /// Windows lets this Shift go up around a key of the number pad.
    fn shift_moves(&self, place: Place, down: bool, made_up: u32) {
        self.move_raw(place, down);
        let raw = Raw {
            scan: u32::from(place.0) | made_up,
            vk: 0xA0 + u32::from(place == SHIFTS[1]),
            down,
            ..Raw::default()
        };
        self.event(&raw, place);
    }

    /// A key moves, by a hand or by a program.
    fn strike(&self, event: &Event) {
        let Press { place, down } = event.press;
        self.made_up(event.extra, place, down);
        let pad = place.is_on_the_pad();
        let (lifted, held) = {
            let mut world = self.world();
            let shift = world.raw.iter().copied().find(|p| SHIFTS.contains(p));
            let lifts = pad && down && event.vk.is_none() && world.num_lock;
            let held = shift.filter(|_| lifts && world.lifted.is_none());
            let lifted = world.lifted;
            if !pad {
                world.lifted = None;
            }
            (lifted, held)
        };
        if let (Some(shift), false) = (lifted, pad) {
            self.shift_moves(shift, true, MADE_UP);
        }
        if let Some(shift) = held {
            self.shift_moves(shift, false, MADE_UP);
            self.world().lifted = Some(shift);
        }
        self.move_raw(place, down);
        if let Some(raw) = self.raw(event) {
            self.event(&raw, place);
        }
        if let (Some(shift), true, false) = (lifted, pad, down) {
            self.world().lifted = None;
            self.shift_moves(shift, true, 0);
        }
    }

    /// The lamp of the number pad is on.
    pub fn num_lock(&self) {
        self.world().num_lock = true;
    }

    /// What the programs made of the presses since the last call.
    #[must_use]
    pub fn seen(&self) -> Vec<Seen> {
        std::mem::take(&mut self.world().seen)
    }

    /// From now on it has the Japanese layout.
    pub fn japanese(&self) {
        self.world().japanese = true;
    }

    /// Before `AltGr` moves, Windows says that the left Ctrl did.
    fn made_up(&self, extra: usize, place: Place, down: bool) {
        if place == ALT_GR {
            let scan = 0x21D;
            let ctrl = Raw {
                scan,
                vk: 0xA2,
                down,
                extra,
                ..Raw::default()
            };
            self.event(&ctrl, LEFT_CTRL);
        }
    }

    /// Somebody presses, holds or releases a key.
    pub fn key(&self, place: Place, down: bool) {
        self.key_from(0, place, down);
    }

    /// The same on a keyboard that a driver marks: `extra` is what it writes.
    pub fn key_from(&self, extra: usize, place: Place, down: bool) {
        self.world().used += 1;
        self.strike(&Event::hidden(Press { place, down }, extra));
    }

    #[must_use]
    pub fn lamp(&self) -> bool {
        self.world().lamp
    }

    /// The screen is locked, or not any more. Windows keeps what is down.
    pub fn lock(&self, on: bool) {
        self.world().locked = on;
        self.front.out_of_sight(false);
    }

    /// A window of an administrator comes to the front, or goes.
    pub fn elevated(&self, on: bool) {
        self.elevated_silently(on);
        self.world().told = on;
        self.front.out_of_sight(on);
    }

    /// The same, but Windows does not report it.
    pub fn elevated_silently(&self, on: bool) {
        self.world().elevated = on;
    }

    pub fn lose_the_hook(&self) {
        self.world().hook_is_gone = true;
    }

    pub fn another_keyrx(&self) {
        self.world().another = true;
    }

    #[must_use]
    pub fn is_hooked(&self) -> bool {
        self.world().hooked
    }

    /// What the programs got since the last call.
    #[must_use]
    pub fn typed(&self) -> Vec<(Place, bool)> {
        std::mem::take(&mut self.world().typed)
    }

    /// What Windows believes to be down.
    #[must_use]
    pub fn held(&self) -> Vec<Place> {
        self.world().down.clone()
    }
}

impl Machine for Pc {
    fn now(&self) -> Micros {
        self.world().now
    }

    fn waker(&self) -> Waker {
        Arc::new(|| {})
    }

    /// Time moves only by [`Pc::pass`].
    fn sleep(&mut self, _: Option<Micros>) {}

    fn hook(&mut self, on: bool) -> Result<(), OsError> {
        let mut world = self.world();
        (world.hooked, world.hook_is_gone) = (on, false);
        Ok(())
    }

    fn look_around(&mut self) -> bool {
        let mut world = self.world();
        let on = world.elevated;
        if std::mem::replace(&mut world.told, on) != on {
            drop(world);
            self.front.out_of_sight(on);
        }
        on
    }

    fn send(&mut self, presses: &[Press]) -> usize {
        if self.world().locked {
            return 0;
        }
        if self.world().elevated {
            return presses.len();
        }
        let front = Arc::clone(&self.front);
        front.while_sending(presses, |events| {
            events.iter().for_each(|event| self.strike(event));
        });
        presses.len()
    }

    fn used(&self) -> u32 {
        self.world().used
    }

    fn ask_hook(&mut self) -> bool {
        let (gone, locked) = {
            let world = self.world();
            (world.hook_is_gone || !world.hooked, world.locked)
        };
        if !gone && !locked {
            let question = Raw {
                injected: true,
                extra: QUESTION,
                ..Raw::default()
            };
            assert_eq!(self.front.see(&question, || 0, || {}), Verdict::Stop);
        }
        !locked
    }

    fn down(&self) -> Vec<Place> {
        self.held()
    }

    fn claim(&mut self) -> Result<bool, OsError> {
        Ok(!self.world().another)
    }
}

/// Pretend drivers and keyboards. Clones say the same.
#[derive(Clone, Debug, Default)]
pub struct Drivers {
    pub theirs: Theirs,
    pub ours: Vec<(u32, String)>,
    pub plugged: Vec<Plugged>,
}

impl crate::drivers::Drivers for Drivers {
    fn theirs(&self) -> Theirs {
        self.theirs.clone()
    }

    fn ours(&self) -> Vec<(u32, String)> {
        self.ours.clone()
    }

    fn plugged(&self) -> Vec<Plugged> {
        self.plugged.clone()
    }
}
