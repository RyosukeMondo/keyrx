//! A pretend Windows in memory, for tests: a keyboard, a hook, a desktop.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use keyrx_engine::Micros;
use keyrx_host::os::{OsError, Waker};

use crate::caps::ASK_FOR_RELEASE;
use crate::drivers::{Plugged, Theirs};
use crate::front::{Front, ASKS_FOR_RELEASE, OURS, OURS_ON_THE_PAD, QUESTION};
use crate::gate::Verdict;
use crate::keys::{Place, Raw, CAPS_LOCK, VK_CAPITAL};
use crate::machine::{Machine, Pad, Press};
use crate::sent::{arrow, Event, SHIFTS};

mod pad;
mod past;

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
    /// Not 0: how Windows gives Shift back is left to chance, see [`Pc::fickle`].
    chance: u64,
    seen: Vec<Seen>,
    /// The hook of another program is asked first and is slow, see [`Pc::slow`].
    slow: bool,
    /// See [`Pc::impatient`].
    impatient: bool,
    /// What Raw Input did not tell yet, and how much of it may wait.
    told_later: std::collections::VecDeque<Raw>,
    tells_after: usize,
    /// What a hand does while keyrx sends, one after each call.
    meanwhile: std::collections::VecDeque<(Place, bool)>,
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
    /// 0 as long as nothing is left to chance (xorshift).
    fn next(&mut self) -> u64 {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 7;
        self.chance ^= self.chance << 17;
        self.chance
    }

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
const MADE_UP: u32 = 0x200;
/// `dwExtraInfo` of another program that sends keys.
const FOREIGN: usize = 0x777;
/// Added to the arrow of a pretend number pad.
const DIGITS: u32 = 0x1000;
/// The number of a key in Windows.
const FIRST_DIGIT: u16 = 0x60;

impl Pc {
    fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn pass(&self, time: Micros) {
        self.world().now += time;
    }

    /// The hook sees it, if there is one, and then perhaps the desktop. `by_hand`:
    /// a key really moved, so Raw Input tells it if no hook stopped it.
    fn event(&self, raw: &Raw, arrives: Place, by_hand: bool) {
        let (hooked, now, time, slow, waits) = {
            let world = self.world();
            let there = world.hooked && !world.hook_is_gone;
            let sees = there && !world.locked && !world.elevated;
            let waits = !world.slow && !world.impatient;
            (sees, world.now, world.used, world.slow, waits)
        };
        let raw = &Raw { time, ..*raw };
        let ask = || self.ask_for_release();
        if !waits {
            self.world().arrive(arrives, raw);
            self.tell(raw, by_hand);
            // A hook that is slower still is not asked at all for a release.
            let is_heard = raw.down || self.world().used.is_multiple_of(2);
            if hooked && is_heard {
                let late = Raw { late: slow, ..*raw };
                self.front.see(&late, || now, ask);
            }
            if !slow {
                // Nobody holds a key for a shorter time than Raw Input needs.
                self.tell_the_rest(0);
            }
            return;
        }
        if !hooked || self.front.see(raw, || now, ask) == Verdict::Pass {
            self.world().arrive(arrives, raw);
            self.tell(raw, by_hand);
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
            (Some(vk), place) if place.is_on_the_pad() && vk >= FIRST_DIGIT => {
                DIGITS + u32::from(arrow(place).unwrap_or(0))
            }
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
            injected: [OURS, OURS_ON_THE_PAD, ASKS_FOR_RELEASE, FOREIGN].contains(&extra),
            extra,
            ..Raw::default()
        })
    }

    fn ask_for_release(&self) {
        for press in ASK_FOR_RELEASE {
            self.strike(&Event::hidden(press, ASKS_FOR_RELEASE));
        }
    }

    /// What the programs made of the presses since the last call.
    #[must_use]
    pub fn seen(&self) -> Vec<Seen> {
        std::mem::take(&mut self.world().seen)
    }

    /// From now on it has the Japanese layout.
    pub fn japanese(&self) {
        self.layout(true);
        self.front.layout_is(Some(true), self.now());
    }

    /// The user takes another layout; nobody is told.
    pub fn layout(&self, japanese: bool) {
        self.world().japanese = japanese;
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
            self.event(&ctrl, LEFT_CTRL, false);
        }
    }

    /// Somebody presses, holds or releases a key.
    pub fn key(&self, place: Place, down: bool) {
        self.key_from(0, place, down);
    }

    /// The same, but at the moment when keyrx has sent something the next time:
    /// a hand does not wait until the loop is done.
    pub fn key_meanwhile(&self, place: Place, down: bool) {
        self.world().meanwhile.push_back((place, down));
    }

    /// The next move of [`Pc::key_meanwhile`] happens now; `false`: none is left.
    pub fn hand_moves(&self) -> bool {
        let next = self.world().meanwhile.pop_front();
        next.map(|(place, down)| self.key(place, down)).is_some()
    }

    /// The same on a keyboard that a driver marks: `extra` is what it writes.
    pub fn key_from(&self, extra: usize, place: Place, down: bool) {
        self.world().used += 1;
        self.strike(&Event::hidden(Press { place, down }, extra));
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
        let japanese = self.world().japanese;
        self.front.layout_is(Some(japanese), self.now());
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
        front.while_sending(presses, self, |events| {
            events.iter().for_each(|event| self.strike(event));
        });
        self.hand_moves();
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

impl Pad for Pc {
    fn shifts(&self) -> Vec<Place> {
        let world = self.world();
        let is_down = |shift: &Place| world.down.contains(shift);
        SHIFTS.into_iter().filter(is_down).collect()
    }

    fn num_lock(&self) -> bool {
        self.world().num_lock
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
